//! Content commands: notes, filters, rules, welcome/goodbye, plus watchers.

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::Me;

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

fn split_first(args: &str) -> (String, String) {
    match args.split_once(char::is_whitespace) {
        Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
        None => (args.trim().to_string(), String::new()),
    }
}

pub async fn save(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let (name, rest) = split_first(&args);
    if name.is_empty() {
        util::send_t(&bot, &state, &msg, "note_usage", &[]).await?;
        return Ok(());
    }
    let content = if !rest.is_empty() {
        rest
    } else if let Some(rep) = msg.reply_to_message() {
        rep.text().unwrap_or("").to_string()
    } else {
        String::new()
    };
    if content.is_empty() {
        util::send_t(&bot, &state, &msg, "note_usage", &[]).await?;
        return Ok(());
    }
    let name = name.to_lowercase();
    repo::notes::save(&state.pool, msg.chat.id.0, &name, &content).await?;
    util::send_t(&bot, &state, &msg, "note_saved", &[&util::esc(&name)]).await?;
    Ok(())
}

pub async fn get(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let name = util::args_of(&msg).to_lowercase();
    if name.is_empty() {
        util::send_t(&bot, &state, &msg, "note_usage", &[]).await?;
        return Ok(());
    }
    match repo::notes::get(&state.pool, msg.chat.id.0, &name).await? {
        Some(n) => {
            let text = n.note_content.unwrap_or_default();
            bot.send_message(msg.chat.id, text).await?;
        }
        None => util::send_t(&bot, &state, &msg, "note_not_found", &[&util::esc(&name)]).await?,
    }
    Ok(())
}

pub async fn notes(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::notes::list(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "note_empty", &[]).await?;
    } else {
        let names = list
            .iter()
            .map(|n| format!("#{}", util::esc(&n.note_name)))
            .collect::<Vec<_>>()
            .join(" ");
        util::send_t(&bot, &state, &msg, "notes_list", &[&names]).await?;
    }
    Ok(())
}

pub async fn clear(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let name = util::args_of(&msg).to_lowercase();
    if repo::notes::delete(&state.pool, msg.chat.id.0, &name).await? {
        util::send_t(&bot, &state, &msg, "note_deleted", &[&util::esc(&name)]).await?;
    } else {
        util::send_t(&bot, &state, &msg, "note_not_found", &[&util::esc(&name)]).await?;
    }
    Ok(())
}

pub async fn filter(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let (keyword, rest) = split_first(&args);
    let reply = if !rest.is_empty() {
        rest
    } else if let Some(rep) = msg.reply_to_message() {
        rep.text().unwrap_or("").to_string()
    } else {
        String::new()
    };
    if keyword.is_empty() || reply.is_empty() {
        util::send_t(&bot, &state, &msg, "filter_usage", &[]).await?;
        return Ok(());
    }
    let keyword = keyword.to_lowercase();
    repo::filters::save(&state.pool, msg.chat.id.0, &keyword, &reply).await?;
    util::send_t(&bot, &state, &msg, "filter_saved", &[&util::esc(&keyword)]).await?;
    Ok(())
}

pub async fn filters(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::filters::list(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "filter_empty", &[]).await?;
    } else {
        let names = list
            .iter()
            .map(|f| format!("<code>{}</code>", util::esc(&f.keyword)))
            .collect::<Vec<_>>()
            .join(", ");
        util::send_t(&bot, &state, &msg, "filters_list", &[&names]).await?;
    }
    Ok(())
}

pub async fn stop(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let keyword = util::args_of(&msg).to_lowercase();
    if repo::filters::delete(&state.pool, msg.chat.id.0, &keyword).await? {
        util::send_t(
            &bot,
            &state,
            &msg,
            "filter_deleted",
            &[&util::esc(&keyword)],
        )
        .await?;
    } else {
        util::send_t(
            &bot,
            &state,
            &msg,
            "filter_not_found",
            &[&util::esc(&keyword)],
        )
        .await?;
    }
    Ok(())
}

pub async fn setrules(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let text = if !args.is_empty() {
        args
    } else if let Some(rep) = msg.reply_to_message() {
        rep.text().unwrap_or("").to_string()
    } else {
        String::new()
    };
    if text.is_empty() {
        util::send_t(&bot, &state, &msg, "rules_usage", &[]).await?;
        return Ok(());
    }
    repo::rules::set(&state.pool, msg.chat.id.0, &text).await?;
    util::send_t(&bot, &state, &msg, "rules_set", &[]).await?;
    Ok(())
}

pub async fn rules(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    match repo::rules::get(&state.pool, msg.chat.id.0).await? {
        Some(r) if r.rules.as_deref().is_some_and(|s| !s.trim().is_empty()) => {
            bot.send_message(msg.chat.id, r.rules.unwrap_or_default())
                .await?;
        }
        _ => util::send_t(&bot, &state, &msg, "rules_none", &[]).await?,
    }
    Ok(())
}

pub async fn resetrules(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::rules::clear(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "rules_cleared", &[]).await?;
    Ok(())
}

async fn greeting_text(bot: &Bot, msg: Message, state: BotState, kind: &str) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    let g = repo::greetings::get(&state.pool, chat_id).await?;
    let (enabled, text) = match (kind, g) {
        ("welcome", Some(g)) => (g.welcome_enabled.unwrap_or(false), g.welcome_text),
        ("welcome", None) => (false, None),
        ("goodbye", Some(g)) => (g.goodbye_enabled.unwrap_or(false), g.goodbye_text),
        _ => (false, None),
    };
    if enabled {
        if let Some(t) = text.filter(|s| !s.trim().is_empty()) {
            bot.send_message(msg.chat.id, t).await?;
        } else {
            util::send_t(bot, &state, &msg, "rules_none", &[]).await?;
        }
    } else {
        util::send_t(
            bot,
            &state,
            &msg,
            if kind == "welcome" {
                "welcome_none"
            } else {
                "goodbye_none"
            },
            &[],
        )
        .await?;
    }
    Ok(())
}

pub async fn welcome(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    greeting_text(&bot, msg, state, "welcome").await
}

pub async fn goodbye(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    greeting_text(&bot, msg, state, "goodbye").await
}

pub async fn setwelcome(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let text = util::args_of(&msg);
    if text.is_empty() {
        util::send_t(&bot, &state, &msg, "greeting_usage", &[]).await?;
        return Ok(());
    }
    repo::greetings::set_welcome(&state.pool, msg.chat.id.0, &text).await?;
    util::send_t(&bot, &state, &msg, "welcome_set", &[]).await?;
    Ok(())
}

pub async fn resetwelcome(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::greetings::reset_welcome(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "welcome_reset", &[]).await?;
    Ok(())
}

pub async fn setgoodbye(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let text = util::args_of(&msg);
    if text.is_empty() {
        util::send_t(&bot, &state, &msg, "greeting_usage", &[]).await?;
        return Ok(());
    }
    repo::greetings::set_goodbye(&state.pool, msg.chat.id.0, &text).await?;
    util::send_t(&bot, &state, &msg, "goodbye_set", &[]).await?;
    Ok(())
}

pub async fn resetgoodbye(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::greetings::reset_goodbye(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "goodbye_reset", &[]).await?;
    Ok(())
}

/// Watcher: new members → welcome message (if enabled).
pub async fn on_join(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    if let Ok(Some(g)) = repo::greetings::get(&state.pool, chat_id).await
        && g.welcome_enabled.unwrap_or(false)
        && let Some(text) = g.welcome_text.filter(|s| !s.trim().is_empty())
    {
        let chat_title = util::esc(msg.chat.title().unwrap_or(""));
        let text = text.replace("{chat}", &chat_title);
        bot.send_message(msg.chat.id, text).await?;
    }
    Ok(())
}

/// Watcher: member left → goodbye message (if enabled).
pub async fn on_leave(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    if let Ok((true, _)) = repo::ferris::cleaner_get(&state.pool, chat_id).await {
        let _ = bot.delete_message(msg.chat.id, msg.id).await;
        return Ok(());
    }
    if let Ok(Some(g)) = repo::greetings::get(&state.pool, chat_id).await
        && g.goodbye_enabled.unwrap_or(false)
        && let Some(text) = g.goodbye_text.filter(|s| !s.trim().is_empty())
    {
        let name = msg
            .left_chat_member()
            .map(|u| util::esc(&u.first_name))
            .unwrap_or_default();
        let text = text.replace("{name}", &name);
        let sent = bot.send_message(msg.chat.id, text).await?;
        if repo::features_extra::greeting_flag(&state.pool, chat_id, "goodbye_clean_old")
            .await
            .unwrap_or(false)
        {
            if let Ok(Some(old)) =
                repo::features_extra::greeting_last_msg(&state.pool, chat_id, "goodbye").await
                && old != sent.id.0 as i64
            {
                let _ = bot
                    .delete_message(msg.chat.id, teloxide::types::MessageId(old as i32))
                    .await;
            }
            let _ = repo::features_extra::greeting_set_last_msg(
                &state.pool,
                chat_id,
                "goodbye",
                sent.id.0 as i64,
            )
            .await;
        }
    }
    Ok(())
}

/// Watcher: plain text → filter keyword match and `#note` trigger.
pub async fn on_text(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let Some(text) = msg.text() else {
        return Ok(());
    };
    let chat_id = msg.chat.id.0;
    if chat_id > 0 {
        return Ok(());
    }

    // `#note` trigger
    if let Some(first) = text.split_whitespace().next()
        && let Some(name) = first.strip_prefix('#')
    {
        let name = name.to_lowercase();
        if let Ok(Some(n)) = repo::notes::get(&state.pool, chat_id, &name).await {
            let content = n.note_content.unwrap_or_default();
            let formatted = content
                .replace(
                    "{name}",
                    &util::esc(
                        msg.from
                            .as_ref()
                            .map(|u| u.first_name.as_str())
                            .unwrap_or(""),
                    ),
                )
                .replace("{chat}", &util::esc(msg.chat.title().unwrap_or("")));
            bot.send_message(msg.chat.id, formatted).await?;
            return Ok(());
        }
    }

    // Filters: token match (case-insensitive)
    if let Ok(list) = repo::filters::list(&state.pool, chat_id).await {
        let lower = text.to_lowercase();
        let tokens: Vec<&str> = lower
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|t| !t.is_empty())
            .collect();
        for f in list {
            let kw = f.keyword.to_lowercase();
            if tokens.iter().any(|t| *t == kw)
                && let Some(reply) = f.filter_reply
            {
                bot.send_message(msg.chat.id, reply).await?;
                break;
            }
        }
    }
    Ok(())
}
