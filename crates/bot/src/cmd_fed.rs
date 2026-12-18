//! Minimal federation commands: /newfed /joinfed /leavefed /fedinfo /fban /unfban.

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::Me;
use teloxide::types::{ChatId, UserId};

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

fn gen_fed_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}", nanos)
}

pub async fn newfed(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let name = util::args_of(&msg);
    if name.is_empty() {
        util::send_t(&bot, &state, &msg, "fed_usage", &[]).await?;
        return Ok(());
    }
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if let Some(existing) = repo::federations::by_owner(&state.pool, uid).await? {
        util::send_t(&bot, &state, &msg, "fed_exists", &[&existing]).await?;
        return Ok(());
    }
    let fed_id = gen_fed_id();
    repo::federations::create(&state.pool, &fed_id, uid, &name).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        "fed_created",
        &[&util::esc(&name), &fed_id],
    )
    .await?;
    Ok(())
}

pub async fn joinfed(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let fed_id = util::args_of(&msg);
    if fed_id.is_empty() {
        util::send_t(&bot, &state, &msg, "joinfed_usage", &[]).await?;
        return Ok(());
    }
    if repo::federations::get(&state.pool, &fed_id)
        .await?
        .is_none()
    {
        util::send_t(&bot, &state, &msg, "fed_not_found", &[&fed_id]).await?;
        return Ok(());
    }
    repo::federations::join_chat(&state.pool, &fed_id, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "joinfed_ok", &[&fed_id]).await?;
    Ok(())
}

pub async fn leavefed(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    if repo::federations::leave_chat(&state.pool, msg.chat.id.0).await? {
        util::send_t(&bot, &state, &msg, "leavefed_ok", &[]).await?;
    } else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
    }
    Ok(())
}

pub async fn fedinfo(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    match repo::federations::chat_fed(&state.pool, msg.chat.id.0).await? {
        Some(fed_id) => {
            let name = repo::federations::get(&state.pool, &fed_id)
                .await?
                .unwrap_or_else(|| fed_id.clone());
            util::send_t(&bot, &state, &msg, "fedinfo", &[&util::esc(&name), &fed_id]).await?;
        }
        None => util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?,
    }
    Ok(())
}

/// Mirror a federation action to the federation's log channel when set.
async fn fed_log(bot: &Bot, state: &BotState, fed_id: &str, text: String) {
    if let Ok(Some(ch)) = repo::fed_extra::fed_log_chat(&state.pool, fed_id).await {
        let _ = bot.send_message(ChatId(ch), text).await;
    }
}

pub async fn fban(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let chat_id = msg.chat.id.0;
    let Some(fed_id) = repo::federations::chat_fed(&state.pool, chat_id).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let args = util::args_of(&msg);
    let Some((uid, name)) = util::resolve_target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let admin_id = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    repo::federations::ban(&state.pool, &fed_id, uid, Some(&args), admin_id).await?;
    let mut banned = 0usize;
    for cid in repo::federations::chats(&state.pool, &fed_id).await? {
        if bot
            .ban_chat_member(ChatId(cid), UserId(uid as u64))
            .send()
            .await
            .is_ok()
        {
            banned += 1;
        }
        // The per-message fed-ban cache must not keep a stale "not banned".
        util::invalidate_fed_ban(&state, cid, uid).await;
    }
    let banned_s = banned.to_string();
    fed_log(
        &bot,
        &state,
        &fed_id,
        format!(
            "[fban] {uid} ({}) by {admin_id} in {chat_id}: {}",
            util::esc(&name),
            util::esc(&args)
        ),
    )
    .await;
    util::send_t(
        &bot,
        &state,
        &msg,
        "fban_done",
        &[&name, &fed_id, &banned_s],
    )
    .await?;
    Ok(())
}

pub async fn unfban(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let chat_id = msg.chat.id.0;
    let Some(fed_id) = repo::federations::chat_fed(&state.pool, chat_id).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let args = util::args_of(&msg);
    let Some((uid, name)) = util::resolve_target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    for cid in repo::federations::chats(&state.pool, &fed_id).await? {
        util::invalidate_fed_ban(&state, cid, uid).await;
    }
    if repo::federations::unban(&state.pool, &fed_id, uid).await? {
        let by = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
        fed_log(
            &bot,
            &state,
            &fed_id,
            format!("[unfban] {uid} ({}) by {by}", util::esc(&name)),
        )
        .await;
        util::send_t(&bot, &state, &msg, "unfban_done", &[&name]).await?;
    } else {
        util::send_t(&bot, &state, &msg, "unfban_none", &[&name]).await?;
    }
    Ok(())
}

pub async fn fbanlist(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let Some(fed_id) = repo::federations::chat_fed(&state.pool, msg.chat.id.0).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let list = repo::fed_extra::bans(&state.pool, &fed_id).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "fbanlist_empty", &[]).await?;
        return Ok(());
    }
    let mut text = crate::i18n::t(&util::lang_for(&state, &msg).await, "fbanlist_header");
    for (uid, reason) in list.iter().take(50) {
        text.push_str(&format!("\n• <code>{uid}</code> {}", util::esc(reason)));
    }
    bot.send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}
