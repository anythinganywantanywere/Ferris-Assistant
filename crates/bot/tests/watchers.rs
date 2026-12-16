//! In-repo watcher logic tests (pure helpers used by the message pipeline).

use ferris_bot::antispam::{fnv1a_hex, heuristic_reason, normalize, over_rate, similarity};
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[test]
fn sample_matcher_flags_duplicate_spam() {
    let sample = normalize("buy cheap rayban sunglasses at my store");
    let incoming = normalize("BUY CHEAP RAYBAN SUNGLASSES AT MY STORE!!!");
    assert!(similarity(&sample, &incoming) >= 0.85);
    let ham = normalize("good morning everyone how are you");
    assert!(similarity(&sample, &ham) < 0.85);
}

#[test]
fn heuristic_flags_link_spam() {
    assert!(heuristic_reason("https://a.com https://b.com t.me/c").is_some());
    assert!(heuristic_reason("hello everyone").is_none());
}

#[test]
fn rate_limiter_blocks_burst() {
    let mut map = HashMap::new();
    let now = Instant::now();
    let mut blocked = false;
    for _ in 0..25 {
        if over_rate(&mut map, -1, 2, now, 18, Duration::from_secs(1)) {
            blocked = true;
        }
    }
    assert!(blocked);
    assert_eq!(fnv1a_hex("x").len(), 16);
}
