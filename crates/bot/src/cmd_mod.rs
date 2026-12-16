//! Moderation commands: ban/kick/mute/warn family + log channel.

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::Me;
use teloxide::types::{ChatId, ChatPermissions, UserId};

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

async fn guard(
    bot: &Bot,
    state: &BotState,
    msg: &Message,
    me: &Me,
    need_restrict: bool,
) -> Option<HandlerResult> {
    let chat_id = msg.chat.id.0;
    if chat_id > 0 {
        let _ = util::send_t(bot, state, msg, "group_only", &[]).await;
        return Some(Ok(()));
    }
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if !util::is_admin(bot, state, chat_id, uid).await {
        let _ = util::send_t(bot, state, msg, "admin_only", &[]).await;
        return Some(Ok(()));
    }
    if need_restrict && !util::bot_can_restrict(bot, me, chat_id).await {
        let _ = util::send_t(bot, state, msg, "bot_no_rights", &[]).await;
        return Some(Ok(()));
    }
    None
}

async fn target_or_reply(bot: &Bot, state: &BotState, msg: &Message) -> Option<(i64, String)> {
    let args = util::args_of(msg);
    match util::resolve_target(state, msg, &args).await {
        Some(t) => {
            let caller = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
            if t.0 == caller {
                let _ = util::send_t(bot, state, msg, "self_target", &[]).await;
                return None;
            }
            Some(t)
        }
        None => {
            let _ = util::send_t(bot, state, msg, "reply_or_id", &[]).await;
            None
        }
    }
}

async fn punish(
    bot: &Bot,
    chat_id: i64,
    user_id: i64,
    mode: &str,
) -> Result<(), teloxide::RequestError> {
    let chat = ChatId(chat_id);
    let user = UserId(user_id as u64);
    match mode {
        "ban" => {
            bot.ban_chat_member(chat, user).send().await?;
        }
        "kick" => {
            bot.ban_chat_member(chat, user).send().await?;
            bot.unban_chat_member(chat, user).send().await?;
        }
        _ => {
            bot.restrict_chat_member(chat, user, ChatPermissions::empty())
                .send()
                .await?;
        }
    }
    Ok(())
}

async fn notify_log(bot: &Bot, state: &BotState, chat_id: i64, text: String) {
    if let Ok(Some(channel)) = repo::logchannels::get(&state.pool, chat_id).await {
        let _ = bot.send_message(ChatId(channel), text).await;
    }
}

pub async fn ban(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        bot.ban_chat_member(msg.chat.id, UserId(uid as u64))
            .send()
            .await?;
        util::send_t(&bot, &state, &msg, "ban_ok", &[&name]).await?;
        notify_log(
            &bot,
            &state,
            msg.chat.id.0,
            format!("Banned {name} (id {uid})"),
        )
        .await;
    }
    Ok(())
}

pub async fn unban(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        bot.unban_chat_member(msg.chat.id, UserId(uid as u64))
            .send()
            .await?;
        util::send_t(&bot, &state, &msg, "unban_ok", &[&name]).await?;
    }
    Ok(())
}

pub async fn kick(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        let chat = msg.chat.id;
        let user = UserId(uid as u64);
        bot.ban_chat_member(chat, user).send().await?;
        bot.unban_chat_member(chat, user).send().await?;
        util::send_t(&bot, &state, &msg, "kick_ok", &[&name]).await?;
        notify_log(
            &bot,
            &state,
            msg.chat.id.0,
            format!("Kicked {name} (id {uid})"),
        )
        .await;
    }
    Ok(())
}

pub async fn mute(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        let chat = msg.chat.id;
        let user = UserId(uid as u64);
        bot.restrict_chat_member(chat, user, ChatPermissions::empty())
            .send()
            .await?;
        util::send_t(&bot, &state, &msg, "mute_ok", &[&name]).await?;
        notify_log(
            &bot,
            &state,
            msg.chat.id.0,
            format!("Muted {name} (id {uid})"),
        )
        .await;
    }
    Ok(())
}

pub async fn unmute(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        let chat = msg.chat.id;
        let user = UserId(uid as u64);
        bot.restrict_chat_member(chat, user, ChatPermissions::all())
            .send()
            .await?;
        util::send_t(&bot, &state, &msg, "unmute_ok", &[&name]).await?;
    }
    Ok(())
}

pub async fn warn(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, false).await.is_some() {
        return Ok(());
    }
    let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await else {
        return Ok(());
    };
    let args = util::args_of(&msg);
    let reason = if msg.reply_to_message().is_some() {
        args.clone()
    } else {
        args.split_once(char::is_whitespace)
            .map(|(_, r)| r.trim().to_string())
            .unwrap_or_default()
    };
    let admin_id = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let chat_id = msg.chat.id.0;
    let _ = repo::users::upsert(&state.pool, uid, None, Some(&name)).await;
    let expiry = repo::features_extra::warns_expiry(&state.pool, chat_id)
        .await
        .unwrap_or(0);
    let _ = repo::features_extra::warns_prune(&state.pool, chat_id, uid, expiry).await;
    let count = repo::warns::add(
        &state.pool,
        chat_id,
        uid,
        serde_json::json!({"reason": reason, "admin_id": admin_id}),
    )
    .await?;
    let settings = repo::warns::settings(&state.pool, chat_id).await?;
    let limit = settings
        .as_ref()
        .and_then(|s| s.warn_limit)
        .unwrap_or(3)
        .max(1);
    let mode = settings
        .as_ref()
        .and_then(|s| s.warn_mode.clone())
        .unwrap_or_else(|| "mute".to_string());
    let count_s = count.to_string();
    let limit_s = limit.to_string();
    util::send_t(
        &bot,
        &state,
        &msg,
        "warn_ok",
        &[&name, &count_s, &limit_s, &reason],
    )
    .await?;
    if count >= limit {
        if let Err(err) = punish(&bot, chat_id, uid, &mode).await {
            tracing::warn!(%err, "warn punishment failed");
        }
        repo::warns::reset(&state.pool, chat_id, uid).await?;
        util::send_t(
            &bot,
            &state,
            &msg,
            "warn_limit_reached",
            &[&name, &limit_s, &mode],
        )
        .await?;
        notify_log(
            &bot,
            &state,
            chat_id,
            format!("{name} reached warn limit ({limit}) -> {mode}"),
        )
        .await;
    }
    Ok(())
}

pub async fn warns(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    let args = util::args_of(&msg);
    let target = util::resolve_target(&state, &msg, &args).await;
    let uid = target
        .as_ref()
        .map(|t| t.0)
        .or_else(|| msg.from.as_ref().map(|u| u.id.0 as i64))
        .unwrap_or(0);
    let name = target.map(|t| t.1).unwrap_or_else(|| "You".to_string());
    let expiry = repo::features_extra::warns_expiry(&state.pool, chat_id)
        .await
        .unwrap_or(0);
    let _ = repo::features_extra::warns_prune(&state.pool, chat_id, uid, expiry).await;
    let row = repo::warns::get_user(&state.pool, chat_id, uid).await?;
    match row {
        None => util::send_t(&bot, &state, &msg, "no_warns", &[&name]).await?,
        Some(w) => {
            let count = w.num_warns.unwrap_or(0).to_string();
            let mut text = crate::i18n::tf(
                &util::lang_for(&state, &msg).await,
                "warns_list_header",
                &[&name, &count],
            );
            if let Some(serde_json::Value::Array(items)) = w.warns {
                for (i, item) in items.iter().enumerate() {
                    let reason = item.get("reason").and_then(|v| v.as_str()).unwrap_or("");
                    text.push_str(&format!("\n{}. {}", i + 1, util::esc(reason)));
                }
            }
            bot.send_message(msg.chat.id, text)
                .parse_mode(teloxide::types::ParseMode::Html)
                .await?;
        }
    }
    Ok(())
}

pub async fn resetwarns(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, false).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        repo::warns::reset(&state.pool, msg.chat.id.0, uid).await?;
        util::send_t(&bot, &state, &msg, "warn_reset", &[&name]).await?;
    }
    Ok(())
}

pub async fn setwarnlimit(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, false).await.is_some() {
        return Ok(());
    }
    let args = util::args_of(&msg);
    match args.trim().parse::<i64>() {
        Ok(n) if n > 0 => {
            repo::warns::set_limit(&state.pool, msg.chat.id.0, n).await?;
            util::send_t(&bot, &state, &msg, "warns_limit_set", &[&n.to_string()]).await?;
        }
        _ => util::send_t(&bot, &state, &msg, "warns_limit_usage", &[]).await?,
    }
    Ok(())
}

pub async fn setwarnmode(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, false).await.is_some() {
        return Ok(());
    }
    let mode = util::args_of(&msg).to_lowercase();
    if !["mute", "ban", "kick"].contains(&mode.as_str()) {
        util::send_t(&bot, &state, &msg, "warns_mode_usage", &[]).await?;
        return Ok(());
    }
    repo::warns::set_mode(&state.pool, msg.chat.id.0, &mode).await?;
    util::send_t(&bot, &state, &msg, "warns_mode_set", &[&mode]).await?;
    Ok(())
}

pub async fn setlog(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, false).await.is_some() {
        return Ok(());
    }
    let args = util::args_of(&msg);
    match args.trim().parse::<i64>() {
        Ok(channel) => {
            repo::logchannels::set(&state.pool, msg.chat.id.0, channel).await?;
            util::send_t(&bot, &state, &msg, "log_set", &[]).await?;
        }
        Err(_) => util::send_t(&bot, &state, &msg, "log_usage", &[]).await?,
    }
    Ok(())
}

pub async fn unsetlog(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, false).await.is_some() {
        return Ok(());
    }
    let removed = repo::logchannels::unset(&state.pool, msg.chat.id.0).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if removed { "log_unset" } else { "log_none" },
        &[],
    )
    .await?;
    Ok(())
}

pub async fn logchannel(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    if chat_id > 0 {
        util::send_t(&bot, &state, &msg, "group_only", &[]).await?;
        return Ok(());
    }
    match repo::logchannels::get(&state.pool, chat_id).await? {
        Some(channel) => {
            util::send_t(&bot, &state, &msg, "log_current", &[&channel.to_string()]).await?
        }
        None => util::send_t(&bot, &state, &msg, "log_none", &[]).await?,
    }
    Ok(())
}

async fn resolve_full(state: &BotState, msg: &Message) -> Option<(i64, String, String)> {
    let args = util::args_of(msg);
    if let Some(rep) = msg.reply_to_message()
        && let Some(u) = &rep.from
    {
        return Some((u.id.0 as i64, util::esc(&u.first_name), args));
    }
    let first = args.split_whitespace().next()?;
    let rest = args
        .split_once(char::is_whitespace)
        .map(|(_, r)| r.trim().to_string())
        .unwrap_or_default();
    if let Some(username) = first.strip_prefix('@') {
        let id = repo::users::by_username(&state.pool, username)
            .await
            .ok()
            .flatten()?;
        return Some((id, util::esc(first), rest));
    }
    let id = first.parse::<i64>().ok()?;
    Some((id, id.to_string(), rest))
}

pub async fn tban(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    let Some((uid, name, rest)) = resolve_full(&state, &msg).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let (dur_tok, reason) = match rest.split_once(char::is_whitespace) {
        Some((d, r)) => (d, r.trim().to_string()),
        None => (rest.as_str(), String::new()),
    };
    let Some(secs) = util::parse_duration(dur_tok) else {
        util::send_t(&bot, &state, &msg, "duration_usage", &[]).await?;
        return Ok(());
    };
    let chat_id = msg.chat.id.0;
    let admin_id = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let _ = repo::users::upsert(&state.pool, uid, None, Some(&name)).await;
    let chat = ChatId(chat_id);
    let user = UserId(uid as u64);
    let Some(until) = chrono::DateTime::from_timestamp(chrono_now() + secs, 0) else {
        util::send_t(&bot, &state, &msg, "duration_usage", &[]).await?;
        return Ok(());
    };
    bot.ban_chat_member(chat, user)
        .until_date(until)
        .send()
        .await?;
    repo::bans::record(
        &state.pool,
        chat_id,
        uid,
        admin_id,
        Some(&reason),
        Some(secs),
    )
    .await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        "tban_ok",
        &[&name, dur_tok, &util::esc(&reason)],
    )
    .await?;
    Ok(())
}

fn chrono_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub async fn restrict(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        bot.restrict_chat_member(msg.chat.id, UserId(uid as u64), ChatPermissions::empty())
            .send()
            .await?;
        util::send_t(&bot, &state, &msg, "restrict_ok", &[&name]).await?;
    }
    Ok(())
}

pub async fn unrestrict(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        bot.restrict_chat_member(msg.chat.id, UserId(uid as u64), ChatPermissions::all())
            .send()
            .await?;
        util::send_t(&bot, &state, &msg, "unrestrict_ok", &[&name]).await?;
    }
    Ok(())
}

pub async fn dban(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        if let Some(rep) = msg.reply_to_message() {
            let _ = bot.delete_message(msg.chat.id, rep.id).await;
        }
        let chat_id = msg.chat.id.0;
        let admin_id = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
        bot.ban_chat_member(msg.chat.id, UserId(uid as u64))
            .send()
            .await?;
        let _ = repo::bans::record(&state.pool, chat_id, uid, admin_id, None, None).await;
        util::send_t(&bot, &state, &msg, "ban_ok", &[&name]).await?;
        notify_log(&bot, &state, chat_id, format!("Banned {name} (id {uid})")).await;
    }
    Ok(())
}

pub async fn dkick(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        if let Some(rep) = msg.reply_to_message() {
            let _ = bot.delete_message(msg.chat.id, rep.id).await;
        }
        let chat = msg.chat.id;
        let user = UserId(uid as u64);
        bot.ban_chat_member(chat, user).send().await?;
        bot.unban_chat_member(chat, user).send().await?;
        util::send_t(&bot, &state, &msg, "kick_ok", &[&name]).await?;
    }
    Ok(())
}

pub async fn banlist(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, false).await.is_some() {
        return Ok(());
    }
    let list = repo::bans::list(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "banlist_empty", &[]).await?;
        return Ok(());
    }
    let mut text = crate::i18n::t(&util::lang_for(&state, &msg).await, "banlist_header");
    for (uid, reason) in list.iter().take(50) {
        text.push_str(&format!("\n• <code>{uid}</code> {}", util::esc(reason)));
    }
    bot.send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

pub async fn baninfo(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, false).await.is_some() {
        return Ok(());
    }
    let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await else {
        return Ok(());
    };
    let list = repo::bans::list(&state.pool, msg.chat.id.0).await?;
    match list.iter().find(|(u, _)| *u == uid) {
        Some((_, reason)) => {
            util::send_t(
                &bot,
                &state,
                &msg,
                "baninfo_item",
                &[&name, &util::esc(reason)],
            )
            .await?
        }
        None => util::send_t(&bot, &state, &msg, "baninfo_none", &[&name]).await?,
    }
    Ok(())
}

pub async fn sban(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        let chat_id = msg.chat.id.0;
        let admin_id = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
        bot.ban_chat_member(msg.chat.id, UserId(uid as u64))
            .send()
            .await?;
        let _ = repo::bans::record(&state.pool, chat_id, uid, admin_id, None, None).await;
        notify_log(&bot, &state, chat_id, format!("Banned {name} (id {uid})")).await;
    }
    Ok(())
}

pub async fn skick(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, true).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        let chat = msg.chat.id;
        let user = UserId(uid as u64);
        bot.ban_chat_member(chat, user).send().await?;
        bot.unban_chat_member(chat, user).send().await?;
        notify_log(
            &bot,
            &state,
            msg.chat.id.0,
            format!("Kicked {name} (id {uid})"),
        )
        .await;
    }
    Ok(())
}

pub async fn rmwarn(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if guard(&bot, &state, &msg, &me, false).await.is_some() {
        return Ok(());
    }
    if let Some((uid, name)) = target_or_reply(&bot, &state, &msg).await {
        match repo::warns::remove_last(&state.pool, msg.chat.id.0, uid).await? {
            Some(remaining) => {
                util::send_t(
                    &bot,
                    &state,
                    &msg,
                    "rmwarn_ok",
                    &[&name, &remaining.to_string()],
                )
                .await?
            }
            None => util::send_t(&bot, &state, &msg, "no_warns", &[&name]).await?,
        }
    }
    Ok(())
}
