//! M8 subset: pins, purges, command disabling.

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::{
    ChatId, InlineKeyboardButton, InlineKeyboardMarkup, Me, MessageId, ParseMode,
};

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

pub async fn pin(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let Some(rep) = msg.reply_to_message() else {
        util::send_t(&bot, &state, &msg, "pin_usage", &[]).await?;
        return Ok(());
    };
    bot.pin_chat_message(msg.chat.id, rep.id).await?;
    let _ = repo::pins::add(&state.pool, msg.chat.id.0, rep.id.0 as i64).await;
    util::send_t(&bot, &state, &msg, "pin_ok", &[]).await?;
    Ok(())
}

pub async fn unpin(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let target = msg.reply_to_message().map(|r| r.id).unwrap_or(msg.id);
    bot.unpin_chat_message(msg.chat.id)
        .message_id(target)
        .await?;
    let _ = repo::pins::remove(&state.pool, msg.chat.id.0, target.0 as i64).await;
    let _ = repo::permapins::remove(&state.pool, msg.chat.id.0, target.0 as i64).await;
    util::send_t(&bot, &state, &msg, "unpin_ok", &[]).await?;
    Ok(())
}

pub async fn pinned(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::pins::list(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "pinned_empty", &[]).await?;
        return Ok(());
    }
    let ids = list
        .iter()
        .map(|m| m.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    util::send_t(&bot, &state, &msg, "pinned_header", &[&ids]).await?;
    Ok(())
}

pub async fn unpinall(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    bot.unpin_all_chat_messages(msg.chat.id).await?;
    repo::pins::clear(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "unpinall_ok", &[]).await?;
    Ok(())
}

pub async fn purge(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let Some(rep) = msg.reply_to_message() else {
        util::send_t(&bot, &state, &msg, "purge_usage", &[]).await?;
        return Ok(());
    };
    let from = rep.id.0;
    let to = msg.id.0;
    let mut deleted = 0usize;
    for id in from..=to {
        if bot
            .delete_message(ChatId(msg.chat.id.0), MessageId(id))
            .await
            .is_ok()
        {
            deleted += 1;
        }
    }
    let n = deleted.to_string();
    util::send_t(&bot, &state, &msg, "purge_ok", &[&n]).await?;
    Ok(())
}

pub async fn del(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let Some(rep) = msg.reply_to_message() else {
        util::send_t(&bot, &state, &msg, "del_usage", &[]).await?;
        return Ok(());
    };
    bot.delete_message(msg.chat.id, rep.id).await?;
    let _ = bot.delete_message(msg.chat.id, msg.id).await;
    Ok(())
}

pub async fn disable(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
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
    if crate::help_catalog::find(&cmd).is_none() {
        util::send_t(&bot, &state, &msg, "disable_unknown", &[&util::esc(&cmd)]).await?;
        return Ok(());
    }
    repo::disable::set(&state.pool, msg.chat.id.0, &cmd, true).await?;
    util::send_t(&bot, &state, &msg, "disabled_ok", &[&cmd]).await?;
    Ok(())
}

pub async fn enable(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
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
    if crate::help_catalog::find(&cmd).is_none() {
        util::send_t(&bot, &state, &msg, "disable_unknown", &[&util::esc(&cmd)]).await?;
        return Ok(());
    }
    repo::disable::set(&state.pool, msg.chat.id.0, &cmd, false).await?;
    util::send_t(&bot, &state, &msg, "enabled_ok", &[&cmd]).await?;
    Ok(())
}

pub async fn disabled(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::disable::list(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "disabled_empty", &[]).await?;
    } else {
        let names = list
            .iter()
            .map(|d| format!("/{}", d.command))
            .collect::<Vec<_>>()
            .join(", ");
        util::send_t(&bot, &state, &msg, "disabled_header", &[&names]).await?;
    }
    Ok(())
}

pub async fn report(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let Some(rep) = msg.reply_to_message() else {
        util::send_t(&bot, &state, &msg, "report_usage", &[]).await?;
        return Ok(());
    };
    let Some(target) = &rep.from else {
        util::send_t(&bot, &state, &msg, "report_usage", &[]).await?;
        return Ok(());
    };
    util::touch(&state, &msg).await;
    let reason = util::args_of(&msg);
    let reporter = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let snippet = rep
        .text()
        .unwrap_or("")
        .chars()
        .take(120)
        .collect::<String>();
    let id = repo::reports::create(
        &state.pool,
        msg.chat.id.0,
        target.id.0 as i64,
        rep.id.0 as i64,
        reporter,
        &reason,
    )
    .await?;
    let id_s = id.to_string();
    util::send_t(&bot, &state, &msg, "report_sent", &[&id_s]).await?;
    if let Ok(Some(channel)) = repo::logchannels::get(&state.pool, msg.chat.id.0).await {
        let text = format!(
            "Report #{id}: user {} (<a href=\"tg://user?id={}\">{}</a>) reason: {} snippet: {}",
            target.id.0,
            target.id.0,
            util::esc(&target.first_name),
            util::esc(&reason),
            util::esc(&snippet)
        );
        let kb = InlineKeyboardMarkup::new(vec![vec![
            InlineKeyboardButton::callback("Ban", format!("rep:ban:{id}")),
            InlineKeyboardButton::callback("Kick", format!("rep:kick:{id}")),
            InlineKeyboardButton::callback("Dismiss", format!("rep:dismiss:{id}")),
        ]]);
        if let Ok(card) = bot
            .send_message(ChatId(channel), text)
            .parse_mode(ParseMode::Html)
            .reply_markup(kb)
            .await
        {
            let _ = repo::reports::set_admin_card(&state.pool, id, channel, card.id.0 as i64).await;
        }
    }
    Ok(())
}

/// Callback `rep:<ban|kick|dismiss>:<id>` from the report card in the log channel.
pub async fn on_report_callback(bot: Bot, q: CallbackQuery, state: BotState) -> HandlerResult {
    crate::CALLBACKS_TOTAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some(data) = q.data.as_deref() else {
        return Ok(());
    };
    let parts: Vec<&str> = data.split(':').collect();
    if parts.len() != 3 || parts[0] != "rep" {
        return Ok(());
    }
    let action = parts[1];
    let Ok(id) = parts[2].parse::<i64>() else {
        return Ok(());
    };
    let Some((chat_id, uid, status)) = repo::reports::get(&state.pool, id).await? else {
        let _ = bot
            .answer_callback_query(q.id.clone())
            .text("Report not found.")
            .await;
        return Ok(());
    };
    let clicker = q.from.id.0 as i64;
    if !util::is_admin(&bot, &state, chat_id, clicker).await {
        let _ = bot
            .answer_callback_query(q.id.clone())
            .text("admin only")
            .await;
        return Ok(());
    }
    if status != "open" {
        let _ = bot
            .answer_callback_query(q.id.clone())
            .text(format!("already {status}"))
            .await;
        return Ok(());
    }
    let (done, label) = match action {
        "ban" => {
            let _ = bot
                .ban_chat_member(ChatId(chat_id), UserId(uid as u64))
                .send()
                .await;
            ("banned", "Banned")
        }
        "kick" => {
            let _ = bot
                .ban_chat_member(ChatId(chat_id), UserId(uid as u64))
                .send()
                .await;
            let _ = bot
                .unban_chat_member(ChatId(chat_id), UserId(uid as u64))
                .send()
                .await;
            ("kicked", "Kicked")
        }
        "dismiss" => ("dismissed", "Dismissed"),
        _ => return Ok(()),
    };
    repo::reports::set_status(&state.pool, id, done, clicker).await?;
    let _ = bot.answer_callback_query(q.id.clone()).text(label).await;
    if let Some(m) = q.message {
        let _ = bot
            .edit_message_text(m.chat().id, m.id(), format!("Report #{id}: {label}"))
            .await;
    }
    Ok(())
}

pub async fn reports(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let list = repo::reports::recent(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "reports_empty", &[]).await?;
        return Ok(());
    }
    let lang = util::lang_for(&state, &msg).await;
    let mut text = crate::i18n::t(&lang, "reports_header");
    for (uid, reason, status) in list.iter() {
        text.push_str(&format!(
            "\\n• <code>{uid}</code> [{status}] {}",
            util::esc(reason)
        ));
    }
    bot.send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

pub async fn adminlist(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let admins = bot.get_chat_administrators(msg.chat.id).await?;
    let lang = util::lang_for(&state, &msg).await;
    let mut text = crate::i18n::t(&lang, "adminlist_header");
    for m in admins.iter().take(50) {
        let u = &m.user;
        let name = if u.username.is_some() {
            format!("@{}", util::esc(u.username.as_deref().unwrap_or("")))
        } else {
            util::esc(&u.first_name)
        };
        text.push_str(&format!("\n• {name} <code>{}</code>", u.id.0));
    }
    bot.send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

pub async fn invitelink(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let link = bot.export_chat_invite_link(msg.chat.id).await?;
    util::send_t(&bot, &state, &msg, "invitelink_ok", &[&util::esc(&link)]).await?;
    Ok(())
}

pub async fn setgtitle(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let title = util::args_of(&msg);
    if title.is_empty() {
        util::send_t(&bot, &state, &msg, "title_usage", &[]).await?;
        return Ok(());
    }
    bot.set_chat_title(msg.chat.id, title).await?;
    util::send_t(&bot, &state, &msg, "title_set", &[]).await?;
    Ok(())
}

pub async fn setgdesc(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let desc = util::args_of(&msg);
    bot.set_chat_description(msg.chat.id)
        .description(desc)
        .await?;
    util::send_t(&bot, &state, &msg, "desc_set", &[]).await?;
    Ok(())
}

pub async fn captchamode(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let mode = util::args_of(&msg).to_lowercase();
    if !["math", "text", "image"].contains(&mode.as_str()) {
        util::send_t(&bot, &state, &msg, "captchamode_usage", &[]).await?;
        return Ok(());
    }
    repo::captcha_cfg::set_mode(&state.pool, msg.chat.id.0, &mode).await?;
    util::send_t(&bot, &state, &msg, "cap_setting_ok", &["mode", &mode]).await?;
    Ok(())
}

pub async fn captchatime(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    match util::args_of(&msg).trim().parse::<i32>() {
        Ok(n) if (1..=10).contains(&n) => {
            repo::captcha_cfg::set_timeout(&state.pool, msg.chat.id.0, n).await?;
            util::send_t(
                &bot,
                &state,
                &msg,
                "cap_setting_ok",
                &["timeout", &n.to_string()],
            )
            .await?;
        }
        _ => util::send_t(&bot, &state, &msg, "captchatime_usage", &[]).await?,
    }
    Ok(())
}

pub async fn captchamaxattempts(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    match util::args_of(&msg).trim().parse::<i32>() {
        Ok(n) if (1..=3).contains(&n) => {
            repo::captcha_cfg::set_max_attempts(&state.pool, msg.chat.id.0, n).await?;
            util::send_t(
                &bot,
                &state,
                &msg,
                "cap_setting_ok",
                &["max_attempts", &n.to_string()],
            )
            .await?;
        }
        _ => util::send_t(&bot, &state, &msg, "captchamax_usage", &[]).await?,
    }
    Ok(())
}

pub async fn captchaaction(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let action = util::args_of(&msg).to_lowercase();
    if !["kick", "ban", "mute"].contains(&action.as_str()) {
        util::send_t(&bot, &state, &msg, "captchaaction_usage", &[]).await?;
        return Ok(());
    }
    repo::captcha_cfg::set_action(&state.pool, msg.chat.id.0, &action).await?;
    util::send_t(&bot, &state, &msg, "cap_setting_ok", &["action", &action]).await?;
    Ok(())
}

/// Watcher for pin changes: keep `/permapin` messages pinned.
pub async fn on_pin_change(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    let Some(pinned) = msg.pinned_message() else {
        return Ok(());
    };
    let pinned_id = pinned.id().0 as i64;
    let list = repo::permapins::list(&state.pool, chat_id).await?;
    if list.is_empty() || list.contains(&pinned_id) {
        return Ok(());
    }
    // Someone pinned another message: put the permanent pin back on top.
    let keep = list[0];
    let _ = bot
        .pin_chat_message(msg.chat.id, MessageId(keep as i32))
        .await;
    Ok(())
}
