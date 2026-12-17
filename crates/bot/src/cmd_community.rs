//! Community commands: leaderboard, rank, polls, recent-message purge,
//! greeting auto-delete timers and weekly backups.

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::{ChatId, InputFile, Me, MessageId, ParseMode};

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

fn split_args(args: &str) -> (String, String) {
    match args.split_once(char::is_whitespace) {
        Some((a, b)) => (a.trim().to_ascii_lowercase(), b.trim().to_string()),
        None => (args.trim().to_ascii_lowercase(), String::new()),
    }
}

/// `/top` — busiest members of the day.
pub async fn top(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    if chat_id > 0 {
        util::send_t(&bot, &state, &msg, "group_only", &[]).await?;
        return Ok(());
    }
    let day = crate::stats::today();
    let rows = repo::chat_stats::top_members(&state.pool, chat_id, &day, 10).await?;
    if rows.is_empty() {
        util::send_t(&bot, &state, &msg, "top_empty", &[]).await?;
        return Ok(());
    }
    let lang = util::lang_for(&state, &msg).await;
    let mut out = crate::i18n::tf(&lang, "top_header", &[&day]);
    for (i, (uid, n)) in rows.iter().enumerate() {
        let name = repo::users::get(&state.pool, *uid)
            .await
            .ok()
            .flatten()
            .and_then(|u| u.name)
            .unwrap_or_else(|| uid.to_string());
        out.push_str(&format!("\n{}. {} — {n}", i + 1, util::esc(&name)));
    }
    bot.send_message(msg.chat.id, out)
        .parse_mode(ParseMode::Html)
        .await?;
    Ok(())
}

/// `/rank [user]` — where someone stands today.
pub async fn rank(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    if chat_id > 0 {
        util::send_t(&bot, &state, &msg, "group_only", &[]).await?;
        return Ok(());
    }
    let args = util::args_of(&msg);
    let (uid, name) = if args.trim().is_empty() {
        match msg.from.as_ref() {
            Some(u) => (u.id.0 as i64, u.first_name.clone()),
            None => return Ok(()),
        }
    } else {
        match util::resolve_target(&state, &msg, &args).await {
            Some(v) => v,
            None => {
                util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
                return Ok(());
            }
        }
    };
    let day = crate::stats::today();
    let rows = repo::chat_stats::top_members(&state.pool, chat_id, &day, 100).await?;
    let pos = rows.iter().position(|(u, _)| *u == uid);
    let count = rows
        .iter()
        .find(|(u, _)| *u == uid)
        .map(|(_, n)| *n)
        .unwrap_or(0);
    let pos_txt = pos
        .map(|p| (p + 1).to_string())
        .unwrap_or_else(|| "-".to_string());
    util::send_t(
        &bot,
        &state,
        &msg,
        "rank_line",
        &[&util::esc(&name), &pos_txt, &count.to_string()],
    )
    .await?;
    Ok(())
}

/// `/poll Question | option | option [| option…]`
pub async fn poll(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let parts: Vec<&str> = args
        .split('|')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() < 3 {
        util::send_t(&bot, &state, &msg, "poll_usage", &[]).await?;
        return Ok(());
    }
    if parts.len() > 11 {
        util::send_t(&bot, &state, &msg, "poll_too_many", &[]).await?;
        return Ok(());
    }
    let question = parts[0].to_string();
    let options: Vec<teloxide::types::InputPollOption> = parts[1..]
        .iter()
        .map(|s| teloxide::types::InputPollOption::new(*s))
        .collect();
    bot.send_poll(msg.chat.id, question, options).await?;
    Ok(())
}

/// `/purgeuser [count]` — delete the recent messages the bot has seen from a user.
pub async fn purgeuser(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let chat_id = msg.chat.id.0;
    let args = util::args_of(&msg);
    let Some((uid, name)) = util::resolve_target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let limit = args
        .split_whitespace()
        .find_map(|t| t.parse::<usize>().ok())
        .unwrap_or(20)
        .clamp(1, 100);
    let ids = crate::msglog::recent(chat_id, uid, limit);
    if ids.is_empty() {
        util::send_t(&bot, &state, &msg, "purgeuser_none", &[&util::esc(&name)]).await?;
        return Ok(());
    }
    let mut deleted = 0usize;
    for id in ids {
        if bot
            .delete_message(ChatId(chat_id), MessageId(id as i32))
            .await
            .is_ok()
        {
            deleted += 1;
        }
    }
    util::send_t(
        &bot,
        &state,
        &msg,
        "purgeuser_ok",
        &[&util::esc(&name), &deleted.to_string()],
    )
    .await?;
    Ok(())
}

/// `/greet [welcome|goodbye] [timer <secs|off>]`
pub async fn greet(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let chat_id = msg.chat.id.0;
    let args = util::args_of(&msg);
    let (first, rest) = split_args(&args);
    let (kind, rest) = match first.as_str() {
        "welcome" => ("welcome", rest),
        "goodbye" => ("goodbye", rest),
        _ => ("welcome", args.clone()),
    };
    let (action, payload) = split_args(&rest);
    match action.as_str() {
        "" | "status" => {
            let secs = repo::greetings::delete_after(&state.pool, chat_id, kind).await?;
            util::send_t(
                &bot,
                &state,
                &msg,
                "greet_status",
                &[
                    kind,
                    if secs == 0 { "off" } else { "on" },
                    &secs.to_string(),
                ],
            )
            .await?;
        }
        "timer" => {
            let secs = if matches!(payload.as_str(), "off" | "0" | "") {
                0
            } else {
                match util::parse_duration(&payload) {
                    Some(s) if (5..=86_400).contains(&s) => s as i32,
                    _ => {
                        util::send_t(&bot, &state, &msg, "greet_usage", &[]).await?;
                        return Ok(());
                    }
                }
            };
            repo::greetings::set_delete_after(&state.pool, chat_id, kind, secs).await?;
            util::send_t(
                &bot,
                &state,
                &msg,
                "greet_timer_set",
                &[kind, &secs.to_string()],
            )
            .await?;
        }
        _ => util::send_t(&bot, &state, &msg, "greet_usage", &[]).await?,
    }
    Ok(())
}

/// `/backup [on|off|now]` — weekly backup to the log channel.
pub async fn backup(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let chat_id = msg.chat.id.0;
    let args = util::args_of(&msg);
    let (sub, _rest) = split_args(&args);
    match sub.as_str() {
        "" | "status" => {
            let on = repo::backup_cfg::enabled(&state.pool, chat_id).await?;
            util::send_t(
                &bot,
                &state,
                &msg,
                "backup_status",
                &[if on { "on" } else { "off" }],
            )
            .await?;
        }
        "on" | "off" => {
            let on = sub == "on";
            repo::backup_cfg::set_enabled(&state.pool, chat_id, on).await?;
            util::send_t(
                &bot,
                &state,
                &msg,
                "toggle_ok",
                &["backup", if on { "on" } else { "off" }],
            )
            .await?;
        }
        "now" => {
            let backup = crate::cmd_ferris::build_backup(&state.pool, chat_id).await?;
            let bytes = serde_json::to_vec_pretty(&backup)?;
            let target = repo::logchannels::get(&state.pool, chat_id)
                .await
                .ok()
                .flatten()
                .unwrap_or(chat_id);
            bot.send_document(
                ChatId(target),
                InputFile::memory(bytes).file_name("ferris-backup.json"),
            )
            .await?;
            util::send_t(&bot, &state, &msg, "backup_sent", &[]).await?;
        }
        _ => util::send_t(&bot, &state, &msg, "backup_usage", &[]).await?,
    }
    Ok(())
}
