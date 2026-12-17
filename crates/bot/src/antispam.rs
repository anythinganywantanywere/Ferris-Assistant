//! Antispam checks for group messages: rate limiting, spam-sample matching,
//! heuristic detection, shared spam samples and spam database lookups.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ferris_db::repo;

use crate::state::BotState;

/// Max messages a non-admin may send inside [`RATE_WINDOW`].
pub const RATE_LIMIT: usize = 18;
pub const RATE_WINDOW: Duration = Duration::from_secs(1);
const DB_CACHE_TTL: Duration = Duration::from_secs(600);

/// Outcome of an antispam check.
pub struct Verdict {
    pub spam: bool,
    pub dry_run: bool,
    pub action: Option<&'static str>,
    pub reason: &'static str,
}

fn allow() -> Verdict {
    Verdict {
        spam: false,
        dry_run: false,
        action: None,
        reason: "",
    }
}

/// Lowercase alphanumeric tokens joined by a single space.
pub fn normalize(text: &str) -> String {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Token shingles: each token plus each adjacent token pair.
fn shingles(norm: &str) -> HashSet<String> {
    let tokens: Vec<&str> = norm.split_whitespace().collect();
    let mut set = HashSet::new();
    for (i, t) in tokens.iter().enumerate() {
        set.insert((*t).to_string());
        if i + 1 < tokens.len() {
            set.insert(format!("{}_{}", t, tokens[i + 1]));
        }
    }
    set
}

/// Jaccard similarity of two normalized texts, in 0.0..=1.0.
pub fn similarity(a_norm: &str, b_norm: &str) -> f64 {
    let a = shingles(a_norm);
    let b = shingles(b_norm);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(&b).count() as f64;
    let union = a.union(&b).count() as f64;
    if union == 0.0 { 0.0 } else { inter / union }
}

/// Stable FNV-1a 64-bit hash as lowercase hex.
pub fn fnv1a_hex(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// Cheap heuristic signals that a message looks like spam.
pub fn heuristic_reason(text: &str) -> Option<&'static str> {
    let links = text.matches("http://").count()
        + text.matches("https://").count()
        + text.matches("t.me/").count();
    if links >= 3 {
        return Some("many links");
    }
    if text.matches('@').count() >= 8 {
        return Some("mention flood");
    }
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let upper = text.chars().filter(|c| c.is_uppercase()).count();
    if letters >= 30 && upper * 100 / letters >= 85 {
        return Some("shouting");
    }
    let emoji = text
        .chars()
        .filter(|c| matches!(*c as u32, 0x1F300..=0x1FAFF | 0x2600..=0x27BF))
        .count();
    if emoji >= 15 {
        return Some("emoji flood");
    }
    None
}

/// Sliding-window rate limiter over (chat, user) message timestamps.
/// Returns true when the sender went over `limit` within `window`.
pub fn over_rate(
    map: &mut HashMap<(i64, i64), VecDeque<Instant>>,
    chat_id: i64,
    user_id: i64,
    now: Instant,
    limit: usize,
    window: Duration,
) -> bool {
    let q = map.entry((chat_id, user_id)).or_default();
    while q.front().is_some_and(|t| now.duration_since(*t) > window) {
        q.pop_front();
    }
    q.push_back(now);
    q.len() > limit
}

type RateMap = HashMap<(i64, i64), VecDeque<Instant>>;
type BanCache = HashMap<(i64, &'static str), (bool, Instant)>;

fn rate_map() -> &'static Mutex<RateMap> {
    static MAP: OnceLock<Mutex<RateMap>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn banned_cache() -> &'static Mutex<BanCache> {
    static CACHE: OnceLock<Mutex<BanCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

async fn fetch_json(url: &str) -> Option<serde_json::Value> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .ok()?;
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<serde_json::Value>().await.ok()
}

async fn cached_lookup(user_id: i64, source: &'static str) -> bool {
    let now = Instant::now();
    if let Ok(cache) = banned_cache().lock()
        && let Some((v, t)) = cache.get(&(user_id, source))
        && now.duration_since(*t) < DB_CACHE_TTL
    {
        return *v;
    }
    let url = match source {
        "cas" => {
            let mut url = format!("https://api.cas.chat/check?user_id={user_id}");
            if let Ok(key) = std::env::var("SPAMDB_CAS_KEY")
                && !key.trim().is_empty()
            {
                url.push_str(&format!("&key={}", key.trim()));
            }
            url
        }
        _ => format!("https://api.lols.bot/account?id={user_id}"),
    };
    let banned = match fetch_json(&url).await {
        Some(v) => {
            v.get("banned").and_then(|b| b.as_bool()).unwrap_or(false)
                || v.get("result")
                    .and_then(|r| r.get("banned"))
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false)
        }
        None => false,
    };
    if let Ok(mut cache) = banned_cache().lock() {
        if cache.len() > 10_000 {
            cache.clear();
        }
        cache.insert((user_id, source), (banned, now));
    }
    banned
}

/// Evaluate all enabled antispam mechanisms for a group message.
pub async fn check(state: &BotState, chat_id: i64, user_id: i64, text: &str) -> Verdict {
    // 1. Always-on flood rate limit (mirrors the classic antispam guard).
    {
        let mut map = rate_map().lock().unwrap_or_else(|e| e.into_inner());
        if over_rate(
            &mut map,
            chat_id,
            user_id,
            Instant::now(),
            RATE_LIMIT,
            RATE_WINDOW,
        ) {
            return Verdict {
                spam: true,
                dry_run: false,
                action: None,
                reason: "flood",
            };
        }
    }

    let (mode, threshold, db_on, db_action, check_cas, check_lols, check_shared, ai_on) =
        match repo::antispam_cfg::cfg(&state.pool, chat_id).await {
            Ok(c) => c,
            Err(_) => return allow(),
        };

    let norm = normalize(text);
    let hash = fnv1a_hex(&norm);

    // 2. Spam-sample similarity filter.
    if mode != "off"
        && !norm.is_empty()
        && let Ok(samples) = repo::antispam_cfg::samples(&state.pool, chat_id).await
    {
        let mut best_spam: f64 = 0.0;
        let mut best_ham: f64 = 0.0;
        for (label, sample_norm) in samples {
            let score = similarity(&norm, &sample_norm);
            if label == "ham" {
                best_ham = best_ham.max(score);
            } else {
                best_spam = best_spam.max(score);
            }
        }
        if best_spam >= threshold && best_spam > best_ham {
            return Verdict {
                spam: true,
                dry_run: mode == "dryrun",
                action: None,
                reason: "spam filter",
            };
        }
    }

    // 3. Shared spam samples (same text flagged as spam in another chat).
    if check_shared
        && !norm.is_empty()
        && let Ok(true) = repo::antispam_cfg::shared_spam_exists(&state.pool, &hash, chat_id).await
    {
        return Verdict {
            spam: true,
            dry_run: false,
            action: db_action_static(&db_action),
            reason: "shared spam sample",
        };
    }

    // 4. AI-style heuristic check.
    if ai_on && let Some(reason) = heuristic_reason(text) {
        return Verdict {
            spam: true,
            dry_run: false,
            action: None,
            reason,
        };
    }

    // 5. Spam database lookups (CAS / lols.bot), cached for 10 minutes.
    if db_on {
        if check_cas && cached_lookup(user_id, "cas").await {
            return Verdict {
                spam: true,
                dry_run: false,
                action: db_action_static(&db_action),
                reason: "cas spam db",
            };
        }
        if check_lols && cached_lookup(user_id, "lols").await {
            return Verdict {
                spam: true,
                dry_run: false,
                action: db_action_static(&db_action),
                reason: "lols spam db",
            };
        }
    }

    allow()
}

/// Extract lowercased hostnames from links in `text` (`http(s)://`, `www.`,
/// `t.me/`). Bare words are ignored so ordinary sentences never match.
pub fn extract_domains(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for token in text.split_whitespace() {
        let t = token.trim_matches(|c: char| {
            matches!(
                c,
                '.' | '!' | '?' | ':' | ';' | ',' | ')' | '(' | '[' | ']' | '"' | '\'' | '<' | '>'
            )
        });
        if t.contains('@') {
            continue;
        }
        let host = if let Some(rest) = t
            .strip_prefix("https://")
            .or_else(|| t.strip_prefix("http://"))
        {
            rest.split(['/', '?', '#']).next().unwrap_or("")
        } else if let Some(rest) = t.strip_prefix("www.") {
            rest.split(['/', '?', '#']).next().unwrap_or("")
        } else if t.starts_with("t.me/") {
            "t.me"
        } else {
            continue;
        };
        let host = host
            .split(':')
            .next()
            .unwrap_or("")
            .trim_start_matches("www.")
            .to_lowercase();
        if host.contains('.') && !host.is_empty() {
            out.push(host);
        }
    }
    out.sort();
    out.dedup();
    out
}

/// True when `domain` is on the allowlist or is a subdomain of an entry.
pub fn domain_allowed(domain: &str, allow: &[String]) -> bool {
    allow.iter().any(|a| {
        let a = a.trim().trim_start_matches("www.").to_lowercase();
        !a.is_empty() && (domain == a || domain.ends_with(&format!(".{a}")))
    })
}

fn db_action_static(action: &str) -> Option<&'static str> {
    match action {
        "ban" => Some("ban"),
        "mute" => Some("mute"),
        _ => None,
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn png_chunk(out: &mut Vec<u8>, typ: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut crc_in = typ.to_vec();
    crc_in.extend_from_slice(data);
    out.extend_from_slice(typ);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_in).to_be_bytes());
}

/// Render a short numeric captcha code into a tiny grayscale PNG.
pub fn make_captcha_png(code: &str) -> Vec<u8> {
    const W: usize = 160;
    const H: usize = 64;
    const SCALE: usize = 5;
    const FONT: [[u8; 7]; 10] = [
        [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        [
            0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110,
        ],
        [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
    ];
    let mut px = vec![255u8; W * H];
    for (i, ch) in code.chars().enumerate() {
        if let Some(d) = ch.to_digit(10) {
            let ox = 12 + i * 34;
            let oy = 14;
            for (row, bits) in FONT[d as usize].iter().enumerate() {
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        for dy in 0..SCALE {
                            for dx in 0..SCALE {
                                let x = ox + col * SCALE + dx;
                                let y = oy + row * SCALE + dy;
                                if x < W && y < H {
                                    px[y * W + x] = 0;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut raw = Vec::with_capacity(H * (W + 1));
    for y in 0..H {
        raw.push(0u8);
        raw.extend_from_slice(&px[y * W..(y + 1) * W]);
    }
    let mut z = vec![0x78u8, 0x01];
    let mut off = 0usize;
    loop {
        let end = (off + 65535).min(raw.len());
        let last = end == raw.len();
        z.push(if last { 1 } else { 0 });
        let len = (end - off) as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(&raw[off..end]);
        off = end;
        if last {
            break;
        }
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(W as u32).to_be_bytes());
    ihdr.extend_from_slice(&(H as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);
    png_chunk(&mut out, b"IDAT", &z);
    png_chunk(&mut out, b"IEND", &[]);
    out
}

/// Periodic cleanup for antispam in-memory maps.
pub fn cleanup_maps() {
    let now = Instant::now();
    if let Ok(mut m) = rate_map().lock() {
        m.retain(|_, q| {
            q.back()
                .is_some_and(|t| now.duration_since(*t) < RATE_WINDOW * 4)
        });
    }
    if let Ok(mut m) = banned_cache().lock() {
        m.retain(|_, (_, t)| now.duration_since(*t) < DB_CACHE_TTL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captcha_png_has_valid_signature() {
        let png = make_captcha_png("1234");
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert!(png.len() > 100);
    }

    #[test]
    fn normalize_strips_punctuation_and_case() {
        assert_eq!(
            normalize(" Cheap  RAY-BAN sunglasses!! "),
            "cheap ray ban sunglasses"
        );
    }

    #[test]
    fn similarity_detects_near_duplicates() {
        let a = normalize("buy cheap rayban sunglasses at my store");
        let b = normalize("BUY CHEAP RAYBAN SUNGLASSES AT MY STORE!!!");
        assert!((similarity(&a, &b) - 1.0).abs() < f64::EPSILON);
        let c = normalize("hello everyone how are you today");
        assert!(similarity(&a, &c) < 0.2);
    }

    #[test]
    fn fnv_hash_is_stable_and_hex() {
        assert_eq!(fnv1a_hex("hello"), fnv1a_hex("hello"));
        assert_ne!(fnv1a_hex("hello"), fnv1a_hex("hello!"));
        assert_eq!(fnv1a_hex("").len(), 16);
    }

    #[test]
    fn heuristic_flags_links_and_shouting() {
        assert_eq!(
            heuristic_reason("https://a.com https://b.com t.me/c"),
            Some("many links")
        );
        assert_eq!(
            heuristic_reason("PLEASE BUY THIS AMAZING PRODUCT RIGHT NOW!!!"),
            Some("shouting")
        );
        assert_eq!(
            heuristic_reason("hello, how is everyone doing today?"),
            None
        );
    }

    #[test]
    fn rate_limiter_allows_limit_then_blocks() {
        let mut map = HashMap::new();
        let now = Instant::now();
        for _ in 0..RATE_LIMIT {
            assert!(!over_rate(&mut map, 1, 2, now, RATE_LIMIT, RATE_WINDOW));
        }
        assert!(over_rate(&mut map, 1, 2, now, RATE_LIMIT, RATE_WINDOW));
    }

    #[test]
    fn rate_limiter_window_resets() {
        let mut map = HashMap::new();
        let now = Instant::now();
        for _ in 0..=RATE_LIMIT {
            over_rate(&mut map, 1, 2, now, RATE_LIMIT, RATE_WINDOW);
        }
        let later = now + RATE_WINDOW + Duration::from_millis(5);
        assert!(!over_rate(&mut map, 1, 2, later, RATE_LIMIT, RATE_WINDOW));
    }
}
