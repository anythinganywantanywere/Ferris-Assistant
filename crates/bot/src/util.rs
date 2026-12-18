//! Shared helpers: language lookup, permission checks, target parsing, HTML.

use std::collections::HashMap;
use std::time::Duration;

use ferris_cache::CacheError;
use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::Me;
use teloxide::types::{ChatId, ChatMemberKind, Message, UserId};

use crate::state::BotState;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Text after the first whitespace-separated token (the command itself).
pub fn args_of(msg: &Message) -> String {
    msg.text()
        .and_then(|t| t.split_once(char::is_whitespace))
        .map(|(_, rest)| rest.trim().to_string())
        .unwrap_or_default()
}

/// Effective language for a message: user language in private, chat language
/// in groups, restricted to `ENABLED_LOCALES`, fallback English.
const LANG_TTL: Duration = Duration::from_secs(120);
type LangCache = HashMap<(i64, bool), (String, std::time::Instant)>;

fn lang_cache() -> &'static std::sync::Mutex<LangCache> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<LangCache>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// Drop the cached language for a chat id / user id after /lang changes it.
pub fn invalidate_lang_cache(id: i64) {
    let mut c = lang_cache().lock().unwrap_or_else(|e| e.into_inner());
    c.remove(&(id, true));
    c.remove(&(id, false));
}

pub async fn lang_for(state: &BotState, msg: &Message) -> String {
    let fallback = || "en".to_string();
    let is_private = msg.chat.id.0 > 0;
    let cache_id = if is_private {
        msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0)
    } else {
        msg.chat.id.0
    };
    if let Ok(c) = lang_cache().lock()
        && let Some((lang, at)) = c.get(&(cache_id, is_private))
        && at.elapsed() < LANG_TTL
    {
        return lang.clone();
    }
    let raw = if msg.chat.id.0 > 0 {
        let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
        repo::users::get(&state.pool, uid)
            .await
            .ok()
            .flatten()
            .and_then(|u| u.language)
    } else {
        repo::chats::get(&state.pool, msg.chat.id.0)
            .await
            .ok()
            .flatten()
            .and_then(|c| c.language)
    };
    let enabled = &state.cfg.enabled_locales;
    let lang = match raw {
        Some(l)
            if enabled.iter().any(|e| e == &l)
                && crate::i18n::available().contains(&l.as_str()) =>
        {
            l
        }
        _ => fallback(),
    };
    if let Ok(mut c) = lang_cache().lock() {
        if c.len() > 5000 {
            c.clear();
        }
        c.insert(
            (cache_id, is_private),
            (lang.clone(), std::time::Instant::now()),
        );
    }
    lang
}

pub async fn is_owner(state: &BotState, user_id: i64) -> bool {
    state.cfg.owner_id == Some(user_id)
}

pub async fn is_dev(state: &BotState, user_id: i64) -> bool {
    matches!(
        repo::devs::get(&state.pool, user_id).await,
        Ok(Some(d)) if d.is_dev.unwrap_or(false) || d.sudo.unwrap_or(false)
    )
}

/// Admin check with a Redis-cached answer (`ferris:adminCache:<chat_id>`).
pub async fn is_admin(bot: &Bot, state: &BotState, chat_id: i64, user_id: i64) -> bool {
    if is_owner(state, user_id).await || is_dev(state, user_id).await {
        return true;
    }
    let key = format!("ferris:adminCache:{chat_id}:{user_id}");
    let bot = bot.clone();
    state
        .cache
        .get_or_load::<bool, _, _>(&key, Duration::from_secs(240), move || async move {
            match bot
                .get_chat_member(ChatId(chat_id), UserId(user_id as u64))
                .await
            {
                Ok(m) => Ok(matches!(
                    m.kind,
                    ChatMemberKind::Administrator(_) | ChatMemberKind::Owner(_)
                )),
                Err(e) => Err(CacheError::Load(e.to_string())),
            }
        })
        .await
        .unwrap_or(false)
}

/// Whether the bot itself may restrict members in this chat.
pub async fn bot_can_restrict(bot: &Bot, me: &Me, chat_id: i64) -> bool {
    match bot.get_chat_member(ChatId(chat_id), me.id).await {
        Ok(m) => match m.kind {
            ChatMemberKind::Owner(_) => true,
            ChatMemberKind::Administrator(a) => a.can_restrict_members,
            _ => false,
        },
        Err(_) => false,
    }
}

/// Resolve the target user from a reply or the first argument
/// (`@username` resolved via the users table, or a numeric id).
pub async fn resolve_target(state: &BotState, msg: &Message, args: &str) -> Option<(i64, String)> {
    if let Some(rep) = msg.reply_to_message()
        && let Some(u) = &rep.from
    {
        return Some((u.id.0 as i64, esc(&u.first_name)));
    }
    let first = args.split_whitespace().next()?;
    if let Some(username) = first.strip_prefix('@') {
        let id = repo::users::by_username(&state.pool, username)
            .await
            .ok()
            .flatten()?;
        return Some((id, esc(first)));
    }
    let id = first.parse::<i64>().ok()?;
    Some((id, id.to_string()))
}

/// Send a localized HTML message to the chat of `msg`.
pub async fn send_t(
    bot: &Bot,
    state: &BotState,
    msg: &Message,
    key: &str,
    args: &[&str],
) -> Result<(), teloxide::RequestError> {
    let lang = lang_for(state, msg).await;
    let text = crate::i18n::tf(&lang, key, args);
    let sent = bot
        .send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    if msg.chat.id.0 < 0
        && repo::features_extra::ephemeral_enabled(&state.pool, msg.chat.id.0)
            .await
            .unwrap_or(false)
    {
        let bot2 = bot.clone();
        let chat = msg.chat.id;
        let mid = sent.id;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(30)).await;
            let _ = bot2.delete_message(chat, mid).await;
        });
    }
    Ok(())
}

/// Group-only + admin (+ optional bot right) guard. Sends a localized refusal
/// and returns false when the caller may not proceed.
/// Ensure the chat and sender exist in the DB (the bot upserts them on intake;
/// notes/filters/warns have FK constraints to chats/users).
pub async fn touch(state: &BotState, msg: &Message) {
    let chat_id = msg.chat.id.0;
    let _ = repo::chats::upsert(&state.pool, chat_id, msg.chat.title()).await;
    if let Some(u) = &msg.from {
        let name = format!(
            "{} {}",
            u.first_name,
            u.last_name.clone().unwrap_or_default()
        )
        .trim()
        .to_string();
        let _ = repo::users::upsert(
            &state.pool,
            u.id.0 as i64,
            u.username.as_deref(),
            Some(&name),
        )
        .await;
        let _ = repo::users::touch_activity(&state.pool, u.id.0 as i64).await;
    }
}

pub async fn admin_guard(
    bot: &Bot,
    state: &BotState,
    msg: &Message,
    me: &Me,
    need_restrict: bool,
) -> bool {
    touch(state, msg).await;
    let chat_id = msg.chat.id.0;
    if chat_id > 0 {
        let _ = send_t(bot, state, msg, "group_only", &[]).await;
        return false;
    }
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if !is_admin(bot, state, chat_id, uid).await {
        let _ = send_t(bot, state, msg, "admin_only", &[]).await;
        return false;
    }
    if need_restrict && !bot_can_restrict(bot, me, chat_id).await {
        let _ = send_t(bot, state, msg, "bot_no_rights", &[]).await;
        return false;
    }
    true
}

/// Parse compact durations: `30s`, `10m`, `1h`, `2d`, `1w` → seconds.
pub fn parse_duration(input: &str) -> Option<i64> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let split = s.find(|c: char| c.is_alphabetic()).unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let n: i64 = num.parse().ok()?;
    if n <= 0 {
        return None;
    }
    let mult = match unit.to_ascii_lowercase().as_str() {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        "w" => 604_800,
        _ => return None,
    };
    Some(n * mult)
}

/// Mirror a join/leave line to the chat's log channel when `cat_joins` is on.
pub async fn log_join_leave(bot: &Bot, state: &BotState, chat_id: i64, text: String) {
    let Ok(Some(ch)) = repo::logchannels::get(&state.pool, chat_id).await else {
        return;
    };
    if !repo::ferris_extra2::log_category_on(&state.pool, chat_id, "joins")
        .await
        .unwrap_or(true)
    {
        return;
    }
    let _ = bot.send_message(ChatId(ch), text).await;
}

/// Cached federation-ban lookup for a chat member (5 minutes).
///
/// Checking on every message keeps the rule effective after someone is
/// federated-banned mid-session; the cache keeps it at one Redis round trip.
pub async fn fed_ban(state: &BotState, chat_id: i64, user_id: i64) -> Option<(String, String)> {
    let key = format!("ferris:fedban:{chat_id}:{user_id}");
    let pool = state.pool.clone();
    state
        .cache
        .get_or_load::<Option<(String, String)>, _, _>(
            &key,
            Duration::from_secs(300),
            move || async move {
                Ok(repo::fed_join::ban_for_user(&pool, chat_id, user_id)
                    .await
                    .ok()
                    .flatten())
            },
        )
        .await
        .ok()
        .flatten()
}

/// Drop the cached federation-ban answer for one member.
pub async fn invalidate_fed_ban(state: &BotState, chat_id: i64, user_id: i64) {
    let key = format!("ferris:fedban:{chat_id}:{user_id}");
    let _ = state.cache.invalidate(&key).await;
}

#[cfg(test)]
mod tests {
    use super::parse_duration;

    #[test]
    fn parses_durations() {
        assert_eq!(parse_duration("30s"), Some(30));
        assert_eq!(parse_duration("10m"), Some(600));
        assert_eq!(parse_duration("2h"), Some(7200));
        assert_eq!(parse_duration("1d"), Some(86_400));
        assert_eq!(parse_duration("1w"), Some(604_800));
        assert_eq!(parse_duration("0m"), None);
        assert_eq!(parse_duration("abc"), None);
        assert_eq!(parse_duration(""), None);
    }
}
