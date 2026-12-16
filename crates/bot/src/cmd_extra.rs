//! Ferris Assistant command batch 1: warn/ban/mute aliases, purge helpers, blacklist
//! helpers, disabling helpers, help texts, misc tools, captcha maintenance.

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::{ChatId, KeyboardRemove, Me, ParseMode, UserId};

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

async fn purge_range(bot: &Bot, msg: &Message, from: i64, to: i64) -> usize {
    let mut deleted = 0usize;
    if from > to {
        return 0;
    }
    for id in from..=to {
        if bot
            .delete_message(ChatId(msg.chat.id.0), teloxide::types::MessageId(id as i32))
            .await
            .is_ok()
        {
            deleted += 1;
        }
    }
    deleted
}

pub async fn dwarn(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if let Some(rep) = msg.reply_to_message() {
        let _ = bot.delete_message(msg.chat.id, rep.id).await;
    }
    crate::cmd_mod::warn(bot, msg, state, me).await
}

pub async fn swarn(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    crate::cmd_mod::warn(bot, msg, state, me).await
}

pub async fn warnings(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    crate::cmd_mod::warns(bot, msg, state).await
}

pub async fn resetallwarns(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let n = repo::ferris_extra::warns_reset_all(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "resetallwarns_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn setwarntime(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let arg = util::args_of(&msg);
    let Some(secs) = util::parse_duration(&arg) else {
        util::send_t(&bot, &state, &msg, "duration_usage", &[]).await?;
        return Ok(());
    };
    let secs_i = i32::try_from(secs).unwrap_or(i32::MAX);
    repo::ferris_extra::warns_set_expiry(&state.pool, msg.chat.id.0, secs_i).await?;
    util::send_t(&bot, &state, &msg, "setwarntime_ok", &[&secs.to_string()]).await?;
    Ok(())
}

pub async fn banme(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    if msg.chat.id.0 > 0 {
        util::send_t(&bot, &state, &msg, "group_only", &[]).await?;
        return Ok(());
    }
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let chat_id = msg.chat.id.0;
    let admin_id = uid;
    let _ = repo::bans::record(&state.pool, chat_id, uid, admin_id, Some("banme"), None).await;
    bot.ban_chat_member(msg.chat.id, UserId(uid as u64))
        .send()
        .await?;
    Ok(())
}

pub async fn kickme(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    if msg.chat.id.0 > 0 {
        util::send_t(&bot, &state, &msg, "group_only", &[]).await?;
        return Ok(());
    }
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let chat = msg.chat.id;
    let user = UserId(uid as u64);
    bot.ban_chat_member(chat, user).send().await?;
    bot.unban_chat_member(chat, user).send().await?;
    Ok(())
}

pub async fn unbanall(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let list = repo::bans::list(&state.pool, msg.chat.id.0).await?;
    let admin_id = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let mut n = 0usize;
    for (uid, _) in list {
        if bot
            .unban_chat_member(msg.chat.id, UserId(uid as u64))
            .send()
            .await
            .is_ok()
        {
            let _ = repo::bans::lift(&state.pool, msg.chat.id.0, uid, admin_id).await;
            n += 1;
        }
    }
    util::send_t(&bot, &state, &msg, "unbanall_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn dmute(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if let Some(rep) = msg.reply_to_message() {
        let _ = bot.delete_message(msg.chat.id, rep.id).await;
    }
    crate::cmd_mod::mute(bot, msg, state, me).await
}

pub async fn smute(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    crate::cmd_mod::mute(bot, msg, state, me).await
}

pub async fn clearall(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let n = repo::ferris_extra::notes_clear_all(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "clearall_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn privnote(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let name = util::args_of(&msg).to_lowercase();
    match repo::ferris_extra::note_toggle_private(&state.pool, msg.chat.id.0, &name).await? {
        Some(private) => {
            util::send_t(
                &bot,
                &state,
                &msg,
                "privnote_ok",
                &[&util::esc(&name), if private { "on" } else { "off" }],
            )
            .await?
        }
        None => util::send_t(&bot, &state, &msg, "note_not_found", &[&util::esc(&name)]).await?,
    }
    Ok(())
}

pub async fn purgefrom(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let Some(rep) = msg.reply_to_message() else {
        util::send_t(&bot, &state, &msg, "purge_usage", &[]).await?;
        return Ok(());
    };
    let n = purge_range(&bot, &msg, rep.id.0 as i64, msg.id.0 as i64).await;
    util::send_t(&bot, &state, &msg, "purge_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn purgeto(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let Some(rep) = msg.reply_to_message() else {
        util::send_t(&bot, &state, &msg, "purge_usage", &[]).await?;
        return Ok(());
    };
    let n = purge_range(&bot, &msg, msg.id.0 as i64 + 1, rep.id.0 as i64).await;
    util::send_t(&bot, &state, &msg, "purge_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn blaction(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let mut parts = args.split_whitespace();
    let (Some(word), Some(action)) = (parts.next(), parts.next()) else {
        util::send_t(&bot, &state, &msg, "blaction_usage", &[]).await?;
        return Ok(());
    };
    let action = action.to_lowercase();
    if !["delete", "mute", "ban", "kick", "warn"].contains(&action.as_str()) {
        util::send_t(&bot, &state, &msg, "blaction_usage", &[]).await?;
        return Ok(());
    }
    let ok = repo::ferris_extra::bl_set_action(
        &state.pool,
        msg.chat.id.0,
        &word.to_lowercase(),
        &action,
    )
    .await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if ok { "blaction_ok" } else { "bl_not_found" },
        &[&util::esc(word)],
    )
    .await?;
    Ok(())
}

pub async fn remallbl(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let n = repo::ferris_extra::bl_clear_all(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "remallbl_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn disableable(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    util::send_t(&bot, &state, &msg, "disableable_info", &[]).await?;
    Ok(())
}

pub async fn disabledel(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let cmd = util::args_of(&msg)
        .trim()
        .trim_start_matches('/')
        .to_lowercase();
    if cmd.is_empty() {
        util::send_t(&bot, &state, &msg, "disable_usage", &[]).await?;
        return Ok(());
    }
    let ok = repo::ferris_extra::disable_remove(&state.pool, msg.chat.id.0, &cmd).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if ok {
            "disabledel_ok"
        } else {
            "disabledel_none"
        },
        &[&cmd],
    )
    .await?;
    Ok(())
}

pub async fn about(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    util::send_t(&bot, &state, &msg, "about_text", &[]).await?;
    Ok(())
}

pub async fn donate(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    util::send_t(&bot, &state, &msg, "donate_text", &[]).await?;
    Ok(())
}

pub async fn extend(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    util::send_t(&bot, &state, &msg, "extend_text", &[]).await?;
    Ok(())
}

pub async fn commands(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    crate::cmd_core::help(bot, msg, state).await
}

pub async fn stickerid(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    if let Some(rep) = msg.reply_to_message()
        && let Some(s) = rep.sticker()
    {
        bot.send_message(
            msg.chat.id,
            format!("sticker id: <code>{}</code>", s.file.id.0),
        )
        .parse_mode(ParseMode::Html)
        .await?;
        return Ok(());
    }
    util::send_t(&bot, &state, &msg, "stickerid_usage", &[]).await?;
    Ok(())
}

pub async fn removebotkeyboard(bot: Bot, msg: Message) -> HandlerResult {
    bot.send_message(msg.chat.id, "Keyboard removed.")
        .reply_markup(KeyboardRemove::new())
        .await?;
    Ok(())
}

pub async fn markdownhelp(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    util::send_t(&bot, &state, &msg, "markdownhelp_text", &[]).await?;
    Ok(())
}

pub async fn delflood(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::antiflood::set_limit(&state.pool, msg.chat.id.0, 0).await?;
    util::send_t(&bot, &state, &msg, "flood_off", &[]).await?;
    Ok(())
}

pub async fn captchaclear(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let n = repo::ferris_extra::captcha_clear(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "captchaclear_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn captchapending(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let n = repo::ferris_extra::captcha_pending(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "captchapending_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn reconnect(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    crate::cmd_ferris::connection(bot, msg, state).await
}

pub async fn stat(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    crate::cmd_ferris::stats(bot, msg, state).await
}

/// /tell <user_id|@username|reply> <message> — delivered when the target next speaks.
pub async fn tell(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let args = util::args_of(&msg);
    let (uid, name, text) = if let Some(rep) = msg.reply_to_message().and_then(|r| r.from.as_ref())
    {
        (rep.id.0 as i64, rep.first_name.clone(), args.clone())
    } else {
        let mut parts = args.splitn(2, char::is_whitespace);
        let first = parts.next().unwrap_or("").to_string();
        let rest = parts.next().unwrap_or("").trim().to_string();
        match util::resolve_target(&state, &msg, &first).await {
            Some((u, n)) => (u, n, rest),
            None => (0, String::new(), String::new()),
        }
    };
    if uid == 0 || text.trim().is_empty() {
        util::send_t(&bot, &state, &msg, "tell_usage", &[]).await?;
        return Ok(());
    }
    let from_id = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    repo::features_extra::tell_add(&state.pool, msg.chat.id.0, from_id, uid, &text).await?;
    util::send_t(&bot, &state, &msg, "tell_ok", &[&name]).await?;
    Ok(())
}
