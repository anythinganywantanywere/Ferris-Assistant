//! Protection: locks, blacklists, antiflood, captcha.

use std::collections::{HashMap, VecDeque};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::Me;
use teloxide::types::{
    ChatId, ChatPermissions, InlineKeyboardButton, InlineKeyboardMarkup, UserId,
};

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

pub const LOCK_TYPES: &[&str] = &[
    "links",
    "stickers",
    "photos",
    "videos",
    "documents",
    "audio",
    "voice",
    "animation",
    "forwards",
    "polls",
];

type FloodMap = HashMap<(i64, i64), VecDeque<Instant>>;
static FLOOD: LazyLock<Mutex<FloodMap>> = LazyLock::new(|| Mutex::new(HashMap::new()));
type RaidMap = HashMap<i64, (VecDeque<Instant>, Option<Instant>)>;
static RAID: LazyLock<Mutex<RaidMap>> = LazyLock::new(|| Mutex::new(HashMap::new()));
type PendingAnswer = HashMap<(i64, i64), (String, Instant)>;
static PENDING_ANSWER: LazyLock<Mutex<PendingAnswer>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static CAPTCHA_TRIES: LazyLock<Mutex<HashMap<(i64, i64), i32>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static PENDING_CAPTCHA: LazyLock<Mutex<HashMap<(i64, i64), ()>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static SED_RE: LazyLock<Option<regex::Regex>> =
    LazyLock::new(|| regex::Regex::new(r"^s/(.*?)/(.*?)/([a-z]*)$").ok());
/// Last time a spam alert was posted per chat (throttles alert floods).
static ALERT_LAST: LazyLock<Mutex<HashMap<i64, Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
/// Minimum gap between spam alerts in one chat.
const ALERT_GAP: Duration = Duration::from_secs(30);

pub async fn lock(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let kind = util::args_of(&msg).to_lowercase();
    if !LOCK_TYPES.contains(&kind.as_str()) {
        util::send_t(&bot, &state, &msg, "lock_usage", &[]).await?;
        return Ok(());
    }
    repo::locks::set(&state.pool, msg.chat.id.0, &kind, true).await?;
    util::send_t(&bot, &state, &msg, "lock_set", &[&kind]).await?;
    Ok(())
}

pub async fn unlock(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let kind = util::args_of(&msg).to_lowercase();
    if !LOCK_TYPES.contains(&kind.as_str()) {
        util::send_t(&bot, &state, &msg, "lock_usage", &[]).await?;
        return Ok(());
    }
    repo::locks::set(&state.pool, msg.chat.id.0, &kind, false).await?;
    util::send_t(&bot, &state, &msg, "lock_unset", &[&kind]).await?;
    Ok(())
}

pub async fn locks(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::locks::list_locked(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "lock_none", &[]).await?;
    } else {
        let names = list
            .iter()
            .map(|l| l.lock_type.clone())
            .collect::<Vec<_>>()
            .join(", ");
        util::send_t(&bot, &state, &msg, "lock_list", &[&names]).await?;
    }
    Ok(())
}

pub async fn locktypes(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let names = LOCK_TYPES.to_vec().join(", ");
    util::send_t(&bot, &state, &msg, "locktypes", &[&names]).await?;
    Ok(())
}

pub async fn addblacklist(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let mut parts = args.splitn(3, char::is_whitespace);
    let Some(word) = parts.next().map(str::trim).filter(|w| !w.is_empty()) else {
        util::send_t(&bot, &state, &msg, "bl_usage", &[]).await?;
        return Ok(());
    };
    let action = parts.next().map(|a| a.to_lowercase());
    let reason = parts.next().map(|r| r.trim().to_string());
    let word = word.to_lowercase();
    repo::blacklists::add(
        &state.pool,
        msg.chat.id.0,
        &word,
        action.as_deref(),
        reason.as_deref(),
    )
    .await?;
    util::send_t(&bot, &state, &msg, "bl_added", &[&util::esc(&word)]).await?;
    Ok(())
}

pub async fn rmblacklist(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let word = util::args_of(&msg).to_lowercase();
    if repo::blacklists::remove(&state.pool, msg.chat.id.0, &word).await? {
        util::send_t(&bot, &state, &msg, "bl_removed", &[&util::esc(&word)]).await?;
    } else {
        util::send_t(&bot, &state, &msg, "bl_not_found", &[&util::esc(&word)]).await?;
    }
    Ok(())
}

pub async fn blacklists(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::blacklists::list(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "bl_none", &[]).await?;
    } else {
        let names = list
            .iter()
            .map(|b| util::esc(&b.word))
            .collect::<Vec<_>>()
            .join(", ");
        util::send_t(&bot, &state, &msg, "bl_list", &[&names]).await?;
    }
    Ok(())
}

pub async fn setflood(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg).to_lowercase();
    let mut parts = args.split_whitespace();
    let first = parts.next().unwrap_or("");
    // `/setflood media <n>` sets the separate media limit.
    if first == "media" {
        match parts.next().and_then(|v| v.parse::<i64>().ok()) {
            Some(n) if n >= 0 => {
                repo::antiflood::set_media_limit(&state.pool, msg.chat.id.0, n).await?;
                util::send_t(&bot, &state, &msg, "flood_media_set", &[&n.to_string()]).await?;
            }
            _ => util::send_t(&bot, &state, &msg, "flood_usage", &[]).await?,
        }
        return Ok(());
    }
    match first.parse::<i64>() {
        Ok(0) => {
            repo::antiflood::set_limit(&state.pool, msg.chat.id.0, 0).await?;
            util::send_t(&bot, &state, &msg, "flood_off", &[]).await?;
        }
        Ok(n) if n > 0 => {
            repo::antiflood::set_limit(&state.pool, msg.chat.id.0, n).await?;
            util::send_t(&bot, &state, &msg, "flood_set", &[&n.to_string()]).await?;
        }
        _ => util::send_t(&bot, &state, &msg, "flood_usage", &[]).await?,
    }
    Ok(())
}

pub async fn flood(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    match repo::antiflood::get(&state.pool, msg.chat.id.0).await? {
        Some(a) if a.flood_limit.unwrap_or(0) > 0 => {
            let limit = a.flood_limit.unwrap_or(0);
            let media = a.media_limit.unwrap_or(0);
            if media > 0 {
                util::send_t(
                    &bot,
                    &state,
                    &msg,
                    "flood_current_media",
                    &[&limit.to_string(), &media.to_string()],
                )
                .await?;
            } else {
                util::send_t(&bot, &state, &msg, "flood_current", &[&limit.to_string()]).await?;
            }
        }
        _ => util::send_t(&bot, &state, &msg, "flood_off", &[]).await?,
    }
    Ok(())
}

pub async fn captcha(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let arg = util::args_of(&msg).to_lowercase();
    match arg.as_str() {
        "on" => {
            repo::captcha::set_enabled(&state.pool, msg.chat.id.0, true).await?;
            util::send_t(&bot, &state, &msg, "captcha_on", &[]).await?;
        }
        "off" => {
            repo::captcha::set_enabled(&state.pool, msg.chat.id.0, false).await?;
            util::send_t(&bot, &state, &msg, "captcha_off", &[]).await?;
        }
        "joinreq" => {
            let cur = repo::captcha_cfg::get_join_requests(&state.pool, msg.chat.id.0)
                .await
                .unwrap_or(false);
            repo::captcha_cfg::set_join_requests(&state.pool, msg.chat.id.0, !cur).await?;
            util::send_t(
                &bot,
                &state,
                &msg,
                "toggle_ok",
                &["join_requests", if cur { "off" } else { "on" }],
            )
            .await?;
        }
        _ => util::send_t(&bot, &state, &msg, "captcha_usage", &[]).await?,
    }
    Ok(())
}

/// Detect whether a message carries one of the "locked" content kinds.
fn message_kinds(msg: &Message) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    if msg.sticker().is_some() {
        kinds.push("stickers");
    }
    if msg.photo().is_some() {
        kinds.push("photos");
    }
    if msg.video().is_some() {
        kinds.push("videos");
    }
    if msg.document().is_some() {
        kinds.push("documents");
    }
    if msg.audio().is_some() {
        kinds.push("audio");
    }
    if msg.voice().is_some() {
        kinds.push("voice");
    }
    if msg.animation().is_some() {
        kinds.push("animation");
    }
    if msg.forward_origin().is_some() {
        kinds.push("forwards");
    }
    if msg.poll().is_some() {
        kinds.push("polls");
    }
    if let Some(entities) = msg.entities() {
        let has_link = entities.iter().any(|e| {
            matches!(
                e.kind,
                teloxide::types::MessageEntityKind::Url
                    | teloxide::types::MessageEntityKind::TextLink { .. }
            )
        });
        if has_link {
            kinds.push("links");
        }
    }
    kinds
}

/// Watcher on every group message: protection rules first, then content
/// (notes/filters) via `cmd_content::on_text`.
pub async fn on_text(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    crate::MESSAGES_TOTAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    util::touch(&state, &msg).await;
    let chat_id = msg.chat.id.0;
    if chat_id > 0 {
        return crate::cmd_content::on_text(bot, msg, state).await;
    }
    let Some(user_id) = msg.from.as_ref().map(|u| u.id.0 as i64) else {
        return Ok(());
    };
    // ignore bot's own messages / other bots
    if msg.from.as_ref().is_some_and(|u| u.is_bot) {
        return Ok(());
    }
    crate::stats::message(chat_id, user_id);
    crate::msglog::record(chat_id, user_id, msg.id.0 as i64);
    // typed captcha answer (math / text modes)
    let pending = PENDING_ANSWER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&(chat_id, user_id))
        .cloned();
    if let Some((expected, deadline)) = pending {
        if Instant::now() > deadline {
            PENDING_ANSWER
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&(chat_id, user_id));
            PENDING_CAPTCHA
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&(chat_id, user_id));
            let _ = bot.delete_message(msg.chat.id, msg.id).await;
            return Ok(());
        }
        let got = msg.text().unwrap_or("").trim().to_string();
        if got.eq_ignore_ascii_case(&expected) {
            let _ = bot
                .restrict_chat_member(
                    ChatId(chat_id),
                    UserId(user_id as u64),
                    ChatPermissions::all(),
                )
                .send()
                .await;
            PENDING_ANSWER
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&(chat_id, user_id));
            PENDING_CAPTCHA
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&(chat_id, user_id));
            CAPTCHA_TRIES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&(chat_id, user_id));
            let _ = util::send_t(&bot, &state, &msg, "captcha_ok", &[]).await;
        } else {
            let _ = bot.delete_message(msg.chat.id, msg.id).await;
            let tries = {
                let mut map = CAPTCHA_TRIES.lock().unwrap_or_else(|e| e.into_inner());
                let e = map.entry((chat_id, user_id)).or_insert(0);
                *e += 1;
                *e
            };
            let max_attempts = repo::captcha_cfg::get_max_attempts(&state.pool, chat_id)
                .await
                .ok()
                .flatten()
                .unwrap_or(3);
            if tries < max_attempts {
                let lang = crate::i18n::t(&lang_for_msg(&state, &msg).await, "captcha_retry_hint");
                let kb = InlineKeyboardMarkup::new(vec![vec![InlineKeyboardButton::callback(
                    crate::i18n::t("en", "captcha_retry_button"),
                    format!("captchare:{chat_id}:{user_id}"),
                )]]);
                let _ = bot.send_message(msg.chat.id, lang).reply_markup(kb).await;
            }
            if tries >= max_attempts {
                let action = repo::captcha_cfg::get_failure_action(&state.pool, chat_id)
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| "kick".to_string());
                CAPTCHA_TRIES
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&(chat_id, user_id));
                PENDING_ANSWER
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&(chat_id, user_id));
                PENDING_CAPTCHA
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&(chat_id, user_id));
                match action.as_str() {
                    "ban" => {
                        let _ = bot
                            .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                    }
                    "mute" => {
                        let _ = bot
                            .restrict_chat_member(
                                ChatId(chat_id),
                                UserId(user_id as u64),
                                ChatPermissions::empty(),
                            )
                            .send()
                            .await;
                    }
                    _ => {
                        let _ = bot
                            .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                        let _ = bot
                            .unban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                    }
                }
            }
        }
        return Ok(());
    }
    // messages posted as a channel identity: clean_linked / anti_channel_pin
    if let Some(sc) = msg.sender_chat.as_ref()
        && sc.id != msg.chat.id
    {
        let (anti_pin, clean_linked) = repo::features_extra::pin_flags(&state.pool, chat_id)
            .await
            .unwrap_or((false, false));
        if clean_linked {
            let _ = bot.delete_message(msg.chat.id, msg.id).await;
            return Ok(());
        }
        if anti_pin {
            let _ = bot.unpin_chat_message(msg.chat.id).message_id(msg.id).await;
        }
    }
    // AFK: sender returns
    if let Ok(Some(_reason)) = repo::ferris::afk_get(&state.pool, user_id).await {
        let _ = repo::ferris::afk_clear(&state.pool, user_id).await;
        let _ = util::send_t(&bot, &state, &msg, "afk_off", &[]).await;
    }
    // AFK: someone replies to an AFK user
    if let Some(rep) = msg.reply_to_message()
        && let Some(u) = &rep.from
        && let Ok(Some(reason)) = repo::ferris::afk_get(&state.pool, u.id.0 as i64).await
    {
        let name = util::esc(&u.first_name);
        let _ = util::send_t(
            &bot,
            &state,
            &msg,
            "afk_notice",
            &[&name, &util::esc(&reason)],
        )
        .await;
    }
    // sed: s/pattern/replacement/flags on a replied message
    if let Some(rep) = msg.reply_to_message()
        && let Some(rep_text) = rep.text()
        && let Some(caps) = SED_RE
            .as_ref()
            .and_then(|r| r.captures(msg.text().unwrap_or("").trim()))
    {
        let pat = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let repl = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        let flags = caps.get(3).map(|m| m.as_str()).unwrap_or("");
        let pattern = if flags.contains('i') {
            format!("(?i){pat}")
        } else {
            pat.to_string()
        };
        if let Ok(re) = regex::Regex::new(&pattern) {
            let out = if flags.contains('g') {
                re.replace_all(rep_text, repl).to_string()
            } else {
                re.replace(rep_text, repl).to_string()
            };
            let _ = bot.send_message(msg.chat.id, out).await;
            return Ok(());
        }
    }
    // Admins bypass locks/blacklist/antiflood? (admins are not flood-filtered)
    let is_admin = util::is_admin(&bot, &state, chat_id, user_id).await;
    let mut acted = false;

    if !is_admin {
        let body = msg.text().or_else(|| msg.caption()).unwrap_or("");
        // global ban enforcement
        if let Ok(Some(reason)) = repo::ferris::gban_reason(&state.pool, user_id).await {
            crate::GBAN_ENFORCEMENTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let _ = bot.delete_message(msg.chat.id, msg.id).await;
            let _ = bot
                .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                .send()
                .await;
            let name = msg
                .from
                .as_ref()
                .map(|u| u.first_name.clone())
                .unwrap_or_default();
            let _ = util::send_t(
                &bot,
                &state,
                &msg,
                "gban_enforced",
                &[&util::esc(&name), &util::esc(&reason)],
            )
            .await;
            return Ok(());
        }
        // federation ban enforcement (cached, so it also catches bans applied
        // after the member joined)
        if let Some((_fed, reason)) = util::fed_ban(&state, chat_id, user_id).await {
            crate::GBAN_ENFORCEMENTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let _ = bot.delete_message(msg.chat.id, msg.id).await;
            let _ = bot
                .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                .send()
                .await;
            let name = msg
                .from
                .as_ref()
                .map(|u| u.first_name.clone())
                .unwrap_or_default();
            let _ = util::send_t(
                &bot,
                &state,
                &msg,
                "fedban_join",
                &[&util::esc(&name), &util::esc(&reason)],
            )
            .await;
            return Ok(());
        }
        // "brb" shortcut marks the sender as AFK
        if body.to_lowercase().split_whitespace().any(|w| w == "brb") {
            let _ = repo::ferris::afk_set(&state.pool, user_id, chat_id, "brb").await;
            let _ = util::send_t(&bot, &state, &msg, "afk_set", &["brb"]).await;
        }
        // antispam: flood rate, spam samples, heuristics and spam db lookups
        let verdict = crate::antispam::check(&state, chat_id, user_id, body).await;
        if verdict.spam {
            crate::ANTISPAM_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            tracing::info!(
                chat_id,
                user_id,
                reason = verdict.reason,
                dry_run = verdict.dry_run,
                "antispam hit"
            );
            if !verdict.dry_run {
                let _ = bot.delete_message(msg.chat.id, msg.id).await;
                // Keep the text for review and post an alert with "Not spam"
                // and "Ban" buttons so admins can correct the filter. Alerts
                // are throttled per chat so a raid cannot flood the group.
                let should_alert = {
                    let now = Instant::now();
                    let mut map = ALERT_LAST.lock().unwrap_or_else(|e| e.into_inner());
                    match map.get(&chat_id) {
                        Some(t) if now.duration_since(*t) < ALERT_GAP => false,
                        _ => {
                            map.insert(chat_id, now);
                            true
                        }
                    }
                };
                if should_alert {
                    let lang = util::lang_for(&state, &msg).await;
                    let norm = crate::antispam::normalize(body);
                    let preview: String = body.chars().take(300).collect();
                    let name = util::esc(
                        msg.from
                            .as_ref()
                            .map(|u| u.first_name.clone())
                            .unwrap_or_default()
                            .as_str(),
                    );
                    let alert_text = format!(
                        "{}\n{}",
                        crate::i18n::tf(&lang, "spam_alert_title", &[verdict.reason]),
                        crate::i18n::tf(
                            &lang,
                            "spam_alert_body",
                            &[&user_id.to_string(), &name, &util::esc(&preview)]
                        )
                    );
                    let target = repo::logchannels::get(&state.pool, chat_id)
                        .await
                        .ok()
                        .flatten()
                        .unwrap_or(chat_id);
                    if let Ok(alert_id) = repo::spam_alerts::add(
                        &state.pool,
                        chat_id,
                        target,
                        0,
                        body,
                        &norm,
                        user_id,
                        verdict.reason,
                    )
                    .await
                    {
                        let kb = InlineKeyboardMarkup::new(vec![vec![
                            InlineKeyboardButton::callback(
                                crate::i18n::t(&lang, "spam_btn_ham"),
                                format!("ham:{alert_id}"),
                            ),
                            InlineKeyboardButton::callback(
                                crate::i18n::t(&lang, "spam_btn_ban"),
                                format!("ham:ban:{alert_id}"),
                            ),
                            InlineKeyboardButton::callback(
                                crate::i18n::t(&lang, "spam_btn_dismiss"),
                                format!("ham:no:{alert_id}"),
                            ),
                        ]]);
                        if let Ok(sent) = bot
                            .send_message(ChatId(target), alert_text)
                            .parse_mode(teloxide::types::ParseMode::Html)
                            .reply_markup(kb)
                            .await
                        {
                            let _ = repo::spam_alerts::set_msg_id(
                                &state.pool,
                                alert_id,
                                sent.id.0 as i64,
                            )
                            .await;
                        }
                    }
                }
                match verdict.action {
                    Some("ban") => {
                        let _ = bot
                            .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                    }
                    Some("mute") => {
                        let _ = bot
                            .restrict_chat_member(
                                ChatId(chat_id),
                                UserId(user_id as u64),
                                ChatPermissions::empty(),
                            )
                            .send()
                            .await;
                    }
                    _ => {}
                }
                return Ok(());
            }
        }

        // auto-mod: block links / forwards, optionally only for new members
        if let Ok(Some(cfg)) = repo::automod::get(&state.pool, chat_id).await
            && cfg.enabled
        {
            let applies = (!cfg.new_members_only
                || repo::automod::is_new_member(
                    &state.pool,
                    chat_id,
                    user_id,
                    cfg.new_member_days,
                )
                .await
                .unwrap_or(false))
                && !repo::automod::is_exempt(&state.pool, chat_id, user_id)
                    .await
                    .unwrap_or(false);
            if applies {
                let mut hit: Option<&'static str> = None;
                if cfg.block_forwards && msg.forward_origin().is_some() {
                    hit = Some("automod_forward");
                }
                if hit.is_none() && cfg.block_links {
                    let body = msg.text().or_else(|| msg.caption()).unwrap_or("");
                    let blocked = crate::antispam::extract_domains(body)
                        .into_iter()
                        .any(|d| !crate::antispam::domain_allowed(&d, &cfg.domain_allowlist));
                    if blocked {
                        hit = Some("automod_link");
                    }
                }
                if let Some(key) = hit {
                    let _ = bot.delete_message(msg.chat.id, msg.id).await;
                    let _ = util::send_t(&bot, &state, &msg, key, &[]).await;
                    return Ok(());
                }
            }
        }

        // locks (some locks can apply to new members only)
        let kinds = message_kinds(&msg);
        let new_days = repo::automod::get(&state.pool, chat_id)
            .await
            .ok()
            .flatten()
            .map(|c| c.new_member_days)
            .unwrap_or(7);
        let is_new = repo::automod::is_new_member(&state.pool, chat_id, user_id, new_days)
            .await
            .unwrap_or(false);
        for kind in &kinds {
            if let Ok(Some((locked, new_only))) = repo::locks::get(&state.pool, chat_id, kind).await
                && locked
                && (!new_only || is_new)
            {
                let _ = bot.delete_message(msg.chat.id, msg.id).await;
                acted = true;
                break;
            }
        }

        // blacklist words (token match)
        if !acted && let Ok(list) = repo::blacklists::list(&state.pool, chat_id).await {
            let text = msg
                .text()
                .or_else(|| msg.caption())
                .unwrap_or("")
                .to_lowercase();
            let tokens: Vec<&str> = text
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .filter(|t| !t.is_empty())
                .collect();
            if let Some(hit) = list.iter().find(|b| {
                let w = b.word.to_lowercase();
                // `/pattern/` entries are regular expressions.
                if w.len() > 2 && w.starts_with('/') && w.ends_with('/') {
                    return regex::Regex::new(&w[1..w.len() - 1])
                        .map(|re| re.is_match(&text))
                        .unwrap_or(false);
                }
                tokens.iter().any(|t| *t == w)
            }) {
                let _ = bot.delete_message(msg.chat.id, msg.id).await;
                acted = true;
                let action = match hit.action.clone() {
                    Some(a) => a,
                    None => repo::ferris::bl_action(&state.pool, chat_id)
                        .await
                        .unwrap_or_else(|_| "delete".to_string()),
                };
                match action.as_str() {
                    "mute" => {
                        let _ = bot
                            .restrict_chat_member(
                                ChatId(chat_id),
                                UserId(user_id as u64),
                                ChatPermissions::empty(),
                            )
                            .send()
                            .await;
                    }
                    "ban" => {
                        let _ = bot
                            .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                    }
                    "kick" => {
                        let _ = bot
                            .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                        let _ = bot
                            .unban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                    }
                    _ => {}
                }
            }
        }

        // antiflood (5 second window)
        if !acted
            && let Ok(Some(cfg)) = repo::antiflood::get(&state.pool, chat_id).await
            && let Some(limit) = cfg.flood_limit
            && limit > 0
        {
            let is_media = msg.photo().is_some()
                || msg.video().is_some()
                || msg.document().is_some()
                || msg.audio().is_some()
                || msg.voice().is_some()
                || msg.animation().is_some()
                || msg.sticker().is_some();
            let limit = if is_media {
                cfg.media_limit.filter(|m| *m > 0).unwrap_or(limit)
            } else {
                limit
            };
            let now = Instant::now();
            let window = Duration::from_secs(5);
            let count = {
                let mut map = FLOOD.lock().unwrap_or_else(|e| e.into_inner());
                let q = map.entry((chat_id, user_id)).or_default();
                while q.front().is_some_and(|t| now.duration_since(*t) > window) {
                    q.pop_front();
                }
                q.push_back(now);
                q.len()
            };
            if count as i64 > limit {
                crate::FLOOD_TRIGGERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let _ = bot.delete_message(msg.chat.id, msg.id).await;
                let _ = util::send_t(&bot, &state, &msg, "flood_triggered", &[]).await;
                match cfg.action.as_deref().unwrap_or("delete") {
                    "mute" => {
                        let _ = bot
                            .restrict_chat_member(
                                ChatId(chat_id),
                                UserId(user_id as u64),
                                ChatPermissions::empty(),
                            )
                            .send()
                            .await;
                    }
                    "ban" => {
                        let _ = bot
                            .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                    }
                    "kick" => {
                        let _ = bot
                            .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                        let _ = bot
                            .unban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                            .send()
                            .await;
                    }
                    _ => {}
                }
                return Ok(());
            }
        }
    }

    if acted {
        return Ok(());
    }
    // deliver pending /tell messages for this sender
    if let Ok(list) = repo::features_extra::tell_take(&state.pool, chat_id, user_id).await {
        for (text, from) in list {
            let line = format!(
                "{} <a href=\"tg://user?id={from}\">→</a> {}",
                util::esc(&text),
                ""
            );
            let _ = bot
                .send_message(msg.chat.id, line)
                .parse_mode(teloxide::types::ParseMode::Html)
                .await;
        }
    }
    // "@admin" mention behaves like /report when it replies to a message
    if msg.text().is_some_and(|t| t.contains("@admin")) && msg.reply_to_message().is_some() {
        return crate::cmd_misc::report(bot, msg, state).await;
    }
    apply_reactions(&bot, &msg, &state, chat_id).await;
    crate::cmd_content::on_text(bot, msg, state).await
}

fn code_len(seed: u64) -> u32 {
    (seed % 3) as u32
}

/// Track joins per chat and report (kick_new_join, raid_just_triggered).
fn raid_hit(chat_id: i64, rt: Option<i32>, at: Option<i32>, auto: Option<i32>) -> (bool, bool) {
    let window = Duration::from_secs(rt.unwrap_or(60).max(1) as u64);
    let action = Duration::from_secs(at.unwrap_or(60).max(1) as u64);
    let threshold = auto.unwrap_or(0).max(0) as usize;
    let now = Instant::now();
    let mut map = RAID.lock().unwrap_or_else(|e| e.into_inner());
    let entry = map
        .entry(chat_id)
        .or_insert_with(|| (VecDeque::new(), None));
    while entry
        .0
        .front()
        .is_some_and(|t| now.duration_since(*t) > window)
    {
        entry.0.pop_front();
    }
    entry.0.push_back(now);
    let active = entry.1.is_some_and(|until| until > now);
    if !active && threshold > 0 && entry.0.len() > threshold {
        entry.1 = Some(now + action);
        return (true, true);
    }
    (active, false)
}

/// Language for the message (small wrapper so the captcha branch stays tidy).
async fn lang_for_msg(state: &BotState, msg: &Message) -> String {
    util::lang_for(state, msg).await
}

/// Per-member join checks: anti-raid, probation, join tracking, federation ban.
/// Returns false when the member was removed and must not get a captcha.
async fn join_checks(
    bot: &Bot,
    state: &BotState,
    msg: &Message,
    chat_id: i64,
    member: &teloxide::types::User,
) -> Result<bool, Box<dyn std::error::Error + Send + Sync>> {
    let target = UserId(member.id.0);
    if let Ok(Some((rt, at, auto))) = repo::ferris_extra2::antiraid_get(&state.pool, chat_id).await
    {
        let (kick, triggered) = raid_hit(chat_id, rt, at, auto);
        if triggered {
            let _ = bot
                .send_message(
                    ChatId(chat_id),
                    "🚨 Raid detected — new joins are being removed for a while.",
                )
                .await;
        }
        if kick {
            let _ = bot.ban_chat_member(ChatId(chat_id), target).send().await;
            return Ok(false);
        }
    }
    if let Ok(Some(secs)) = repo::features_extra::probation_duration(&state.pool, chat_id).await {
        // `block_media` keeps text allowed but blocks photos/videos/files.
        let perms = if repo::ferris_extra2::probation_block_media(&state.pool, chat_id)
            .await
            .unwrap_or(true)
        {
            ChatPermissions::SEND_MESSAGES
        } else {
            ChatPermissions::empty()
        };
        let _ = bot
            .restrict_chat_member(ChatId(chat_id), target, perms)
            .send()
            .await;
        let bot2 = bot.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(secs as u64)).await;
            let _ = bot2
                .restrict_chat_member(ChatId(chat_id), target, ChatPermissions::all())
                .send()
                .await;
        });
    }
    // Track the join for auto-mod's "new members only" window.
    let _ = repo::automod::join_record(&state.pool, chat_id, member.id.0 as i64).await;
    let _ = repo::chat_members::add(&state.pool, chat_id, member.id.0 as i64).await;
    // Federation ban enforcement on join (own federation + subscriptions).
    if let Ok(Some((_fed_id, reason))) =
        repo::fed_join::ban_for_user(&state.pool, chat_id, member.id.0 as i64).await
    {
        crate::GBAN_ENFORCEMENTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let _ = bot.ban_chat_member(ChatId(chat_id), target).send().await;
        let text = crate::i18n::tf(
            &util::lang_for(state, msg).await,
            "fedban_join",
            &[&util::esc(&member.first_name), &util::esc(&reason)],
        );
        let _ = bot.send_message(ChatId(chat_id), text).await;
        return Ok(false);
    }
    crate::stats::join(chat_id);
    util::log_join_leave(
        bot,
        state,
        chat_id,
        format!("[join] {} ({})", util::esc(&member.first_name), member.id.0),
    )
    .await;
    Ok(true)
}

/// Restrict one new member and send the configured captcha challenge.
async fn send_captcha(
    bot: &Bot,
    state: &BotState,
    chat_id: i64,
    member: &teloxide::types::User,
    lang: &str,
) -> HandlerResult {
    let uid = member.id.0 as i64;
    if let Err(err) = bot
        .restrict_chat_member(
            ChatId(chat_id),
            UserId(uid as u64),
            ChatPermissions::empty(),
        )
        .send()
        .await
    {
        tracing::warn!(%err, "captcha restrict failed");
        return Ok(());
    }
    PENDING_CAPTCHA
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert((chat_id, uid), ());
    let mode = repo::captcha_cfg::get_mode(&state.pool, chat_id)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "math".to_string());
    let timeout_secs = repo::captcha_cfg::get_timeout(&state.pool, chat_id)
        .await
        .ok()
        .flatten()
        .unwrap_or(60)
        .clamp(1, 600) as u64;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let seed = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64)
        + uid as u64;
    if mode == "math" {
        let a = 2 + (seed % 9);
        let b = 2 + ((seed / 7) % 9);
        let answer = (a + b).to_string();
        PENDING_ANSWER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert((chat_id, uid), (answer, deadline));
        bot.send_message(
            ChatId(chat_id),
            format!(
                "🔐 Captcha: berapa {} + {}? Balas dengan jawaban angkanya.",
                a, b
            ),
        )
        .await?;
        return Ok(());
    }
    if mode == "image" {
        let len = code_len(seed);
        let code: String = (0..4)
            .map(|i| char::from(b'0' + ((seed >> (i * 6 + len)) % 10) as u8))
            .collect();
        PENDING_ANSWER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert((chat_id, uid), (code.clone(), deadline));
        let png = crate::antispam::make_captcha_png(&code);
        bot.send_photo(
            ChatId(chat_id),
            teloxide::types::InputFile::memory(png).file_name("captcha.png"),
        )
        .caption("🔐 Captcha: ketik kode angka di gambar ini.")
        .await?;
        return Ok(());
    }
    if mode == "text" {
        let chars: Vec<char> = "ABCDEFGHJKLMNPQRSTUVWXYZ".chars().collect();
        let code: String = (0..5)
            .map(|i| chars[((seed >> (i * 5)) as usize + i * 7) % chars.len()])
            .collect();
        PENDING_ANSWER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert((chat_id, uid), (code.clone(), deadline));
        bot.send_message(
            ChatId(chat_id),
            format!("🔐 Captcha: ketik kode ini untuk verifikasi: <code>{code}</code>"),
        )
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
        return Ok(());
    }
    let text = crate::i18n::tf(lang, "captcha_text", &[&util::esc(&member.first_name)]);
    let kb = InlineKeyboardMarkup::new(vec![vec![InlineKeyboardButton::callback(
        crate::i18n::t(lang, "captcha_button"),
        format!("captcha:{chat_id}:{uid}"),
    )]]);
    bot.send_message(ChatId(chat_id), text)
        .reply_markup(kb)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

/// Watcher: new members → anti-raid / probation / fban, welcome, captcha.
/// Handles every member in a batched join service message, not just the first.
pub async fn on_join_captcha(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    util::touch(&state, &msg).await;
    let chat_id = msg.chat.id.0;
    if let Ok((true, _)) = repo::ferris::cleaner_get(&state.pool, chat_id).await {
        let _ = bot.delete_message(msg.chat.id, msg.id).await;
        return Ok(());
    }
    let Some(members) = msg.new_chat_members() else {
        return Ok(());
    };
    let members: Vec<teloxide::types::User> =
        members.iter().filter(|m| !m.is_bot).cloned().collect();
    if members.is_empty() {
        return Ok(());
    }
    let mut allowed = Vec::new();
    for m in &members {
        if join_checks(&bot, &state, &msg, chat_id, m).await? {
            allowed.push(m.clone());
        }
    }
    if allowed.is_empty() {
        return Ok(());
    }
    if let Ok(Some(g)) = repo::greetings::get(&state.pool, chat_id).await
        && g.welcome_enabled.unwrap_or(false)
    {
        crate::cmd_content::deliver_welcome(&bot, &state, &msg, &g).await?;
    }
    if !repo::captcha::enabled(&state.pool, chat_id)
        .await
        .unwrap_or(false)
    {
        return Ok(());
    }
    if !util::bot_can_restrict(&bot, &me, chat_id).await {
        return Ok(());
    }
    let lang = util::lang_for(&state, &msg).await;
    for m in &allowed {
        send_captcha(&bot, &state, chat_id, m, &lang).await?;
    }
    Ok(())
}

/// Callback handler for `captcha:<chat_id>:<user_id>`.
pub async fn on_captcha_callback(bot: Bot, q: CallbackQuery, state: BotState) -> HandlerResult {
    crate::CALLBACKS_TOTAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some(data) = q.data.as_deref() else {
        return Ok(());
    };
    let parts: Vec<&str> = data.split(':').collect();
    if parts.len() != 3 || !matches!(parts[0], "captcha" | "captchare") {
        return Ok(());
    }
    let (Ok(chat_id), Ok(user_id)) = (parts[1].parse::<i64>(), parts[2].parse::<i64>()) else {
        return Ok(());
    };
    let clicker = q.from.id.0 as i64;
    if clicker != user_id {
        bot.answer_callback_query(q.id.clone())
            .text(crate::i18n::t("en", "captcha_wrong_user"))
            .await
            .ok();
        return Ok(());
    }
    // "captchare" = ask for a fresh challenge without spending an attempt.
    if parts[0] == "captchare" {
        let lang = repo::chats::get(&state.pool, chat_id)
            .await
            .ok()
            .flatten()
            .and_then(|c| c.language)
            .unwrap_or_else(|| "en".to_string());
        let _ = bot.answer_callback_query(q.id.clone()).await;
        send_captcha(&bot, &state, chat_id, &q.from, &lang).await?;
        return Ok(());
    }
    let _ = bot
        .restrict_chat_member(
            ChatId(chat_id),
            UserId(user_id as u64),
            ChatPermissions::all(),
        )
        .send()
        .await;
    PENDING_CAPTCHA
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&(chat_id, user_id));
    let _ = bot.answer_callback_query(q.id.clone()).text("OK").await;
    if let Some(m) = q.message {
        let mid = m.id();
        if let Err(err) = bot
            .edit_message_text(ChatId(chat_id), mid, crate::i18n::t("en", "captcha_ok"))
            .await
        {
            tracing::debug!(%err, "captcha message edit failed");
        }
    }
    let _ = state.pool;
    Ok(())
}

/// Keyword reactions watcher helper (called from on_text).
pub async fn apply_reactions(bot: &Bot, msg: &Message, state: &BotState, chat_id: i64) {
    if let Ok(list) = repo::ferris::reaction_list(&state.pool, chat_id).await
        && !list.is_empty()
        && let Some(text) = msg.text()
    {
        let lower = text.to_lowercase();
        let tokens: Vec<&str> = lower
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|t| !t.is_empty())
            .collect();
        if let Some((_, emoji)) = list
            .iter()
            .find(|(k, _)| tokens.iter().any(|t| *t == k.to_lowercase()))
        {
            let _ = bot
                .set_message_reaction(msg.chat.id, msg.id)
                .reaction(vec![teloxide::types::ReactionType::Emoji {
                    emoji: emoji.clone(),
                }])
                .send()
                .await;
        }
    }
}

/// Sticker blacklist watcher.
pub async fn on_sticker(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    if chat_id > 0 {
        return Ok(());
    }
    let Some(sticker) = msg.sticker() else {
        return Ok(());
    };
    let fid = sticker.file.id.0.clone();
    if !repo::ferris::sticker_has(&state.pool, chat_id, &fid)
        .await
        .unwrap_or(false)
    {
        return Ok(());
    }
    let user_id = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let _ = bot.delete_message(msg.chat.id, msg.id).await;
    let action = repo::ferris::sticker_action(&state.pool, chat_id)
        .await
        .unwrap_or_else(|_| "delete".to_string());
    match action.as_str() {
        "mute" => {
            let _ = bot
                .restrict_chat_member(
                    ChatId(chat_id),
                    UserId(user_id as u64),
                    ChatPermissions::empty(),
                )
                .send()
                .await;
        }
        "ban" => {
            let _ = bot
                .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                .send()
                .await;
        }
        "kick" => {
            let _ = bot
                .ban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                .send()
                .await;
            let _ = bot
                .unban_chat_member(ChatId(chat_id), UserId(user_id as u64))
                .send()
                .await;
        }
        _ => {}
    }
    Ok(())
}

/// Join requests: federation bans are declined, and `join_requests` keeps
/// auto-approve limited to users on the approved list.
pub async fn on_join_request(
    bot: Bot,
    req: teloxide::types::ChatJoinRequest,
    state: BotState,
) -> HandlerResult {
    let chat_id = req.chat.id.0;
    let uid = req.from.id.0 as i64;
    if let Ok(Some((_fed, reason))) = repo::fed_join::ban_for_user(&state.pool, chat_id, uid).await
    {
        let _ = bot
            .decline_chat_join_request(req.chat.id, req.from.id)
            .await;
        let lang = repo::chats::get(&state.pool, chat_id)
            .await
            .ok()
            .flatten()
            .and_then(|c| c.language)
            .unwrap_or_else(|| "en".to_string());
        let text = crate::i18n::tf(
            &lang,
            "fedban_join",
            &[&util::esc(&req.from.first_name), &util::esc(&reason)],
        );
        let _ = bot.send_message(req.chat.id, text).await;
        return Ok(());
    }
    if !repo::features_extra::greeting_flag(&state.pool, chat_id, "auto_approve")
        .await
        .unwrap_or(false)
    {
        return Ok(());
    }
    let strict = repo::captcha_cfg::get_join_requests(&state.pool, chat_id)
        .await
        .unwrap_or(false);
    if strict
        && !repo::ferris_extra2::is_approved(&state.pool, chat_id, uid)
            .await
            .unwrap_or(false)
    {
        return Ok(());
    }
    let _ = bot
        .approve_chat_join_request(req.chat.id, req.from.id)
        .await;
    Ok(())
}

/// Callback handler for `ham:<id>` (mark as ham) and `ham:no:<id>` (dismiss).
pub async fn on_ham_callback(bot: Bot, q: CallbackQuery, state: BotState) -> HandlerResult {
    crate::CALLBACKS_TOTAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some(data) = q.data.as_deref() else {
        return Ok(());
    };
    let Some(rest) = data.strip_prefix("ham:") else {
        return Ok(());
    };
    let (action, id_str) = if let Some(s) = rest.strip_prefix("no:") {
        ("dismiss", s)
    } else if let Some(s) = rest.strip_prefix("ban:") {
        ("ban", s)
    } else {
        ("ham", rest)
    };
    let Ok(id) = id_str.parse::<i64>() else {
        return Ok(());
    };
    let Some((chat_id, text, normalized, sender_id)) =
        repo::spam_alerts::get(&state.pool, id).await?
    else {
        let _ = bot
            .answer_callback_query(q.id.clone())
            .text(crate::i18n::t("en", "spam_alert_expired"))
            .await;
        return Ok(());
    };
    let uid = q.from.id.0 as i64;
    if !util::is_admin(&bot, &state, chat_id, uid).await {
        let _ = bot
            .answer_callback_query(q.id.clone())
            .text(crate::i18n::t("en", "admin_only"))
            .await;
        return Ok(());
    }
    let lang = repo::chats::get(&state.pool, chat_id)
        .await
        .ok()
        .flatten()
        .and_then(|c| c.language)
        .unwrap_or_else(|| "en".to_string());
    let done_key = match action {
        "dismiss" => {
            let _ = repo::spam_alerts::delete(&state.pool, id).await;
            "spam_alert_dismissed"
        }
        "ban" => {
            if sender_id != 0 {
                let _ = bot
                    .ban_chat_member(ChatId(chat_id), UserId(sender_id as u64))
                    .send()
                    .await;
            }
            let _ = repo::spam_alerts::delete(&state.pool, id).await;
            "spam_alert_banned"
        }
        _ => {
            let hash = crate::antispam::fnv1a_hex(&normalized);
            repo::antispam_cfg::sample_add(
                &state.pool,
                chat_id,
                "ham",
                &text,
                &normalized,
                &hash,
                sender_id,
                uid,
            )
            .await?;
            let _ = repo::spam_alerts::delete(&state.pool, id).await;
            "spam_marked_ham"
        }
    };
    let _ = bot
        .answer_callback_query(q.id.clone())
        .text(crate::i18n::t(&lang, done_key))
        .await;
    if let Some(m) = q.message {
        let _ = bot
            .edit_message_text(m.chat().id, m.id(), crate::i18n::t(&lang, done_key))
            .await;
    }
    Ok(())
}

/// Number of members currently waiting on a captcha in this chat.
pub fn pending_count(chat_id: i64) -> usize {
    PENDING_CAPTCHA
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .keys()
        .filter(|(c, _)| *c == chat_id)
        .count()
}

/// Drop every pending captcha in this chat, returning how many were cleared.
pub fn clear_pending(chat_id: i64) -> usize {
    let mut map = PENDING_CAPTCHA.lock().unwrap_or_else(|e| e.into_inner());
    let before = map.len();
    map.retain(|(c, _), _| *c != chat_id);
    let cleared = before - map.len();
    drop(map);
    let mut ans = PENDING_ANSWER.lock().unwrap_or_else(|e| e.into_inner());
    ans.retain(|(c, _), _| *c != chat_id);
    cleared
}

/// Periodic cleanup for watcher in-memory maps.
pub fn cleanup_maps() {
    let now = Instant::now();
    if let Ok(mut m) = PENDING_ANSWER.lock() {
        m.retain(|_, (_, deadline)| *deadline > now);
    }
    let mut tries_map = CAPTCHA_TRIES.lock().unwrap_or_else(|e| e.into_inner());
    if tries_map.len() > 5000 {
        tries_map.clear();
    }
    drop(tries_map);
    if let Ok(mut m) = RAID.lock() {
        m.retain(|_, (q, until)| {
            until.is_some_and(|u| u > now)
                || q.back()
                    .is_some_and(|t| now.duration_since(*t) < Duration::from_secs(3600))
        });
    }
    if let Ok(mut m) = ALERT_LAST.lock() {
        m.retain(|_, t| now.duration_since(*t) < ALERT_GAP * 10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raid_triggers_after_threshold_and_kicks_while_active() {
        let chat = -9988;
        let (k1, t1) = raid_hit(chat, Some(60), Some(60), Some(2));
        let (k2, t2) = raid_hit(chat, Some(60), Some(60), Some(2));
        let (k3, t3) = raid_hit(chat, Some(60), Some(60), Some(2));
        let (k4, _) = raid_hit(chat, Some(60), Some(60), Some(2));
        assert!(!k1 && !t1);
        assert!(!k2 && !t2);
        assert!(k3 && t3);
        assert!(k4);
    }
}
