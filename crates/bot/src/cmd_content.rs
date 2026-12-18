//! Content commands: notes, filters, rules, welcome/goodbye, plus watchers.

use std::time::Duration;

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::{FileId, InlineKeyboardButton, InlineKeyboardMarkup, InputFile, Me};

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

fn split_first(args: &str) -> (String, String) {
    match args.split_once(char::is_whitespace) {
        Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
        None => (args.trim().to_string(), String::new()),
    }
}

/// Media attached to a message: (file_id, kind).
fn media_of(m: &Message) -> Option<(String, &'static str)> {
    if let Some(p) = m.photo() {
        return p.last().map(|s| (s.file.id.0.clone(), "photo"));
    }
    if let Some(v) = m.video() {
        return Some((v.file.id.0.clone(), "video"));
    }
    if let Some(a) = m.animation() {
        return Some((a.file.id.0.clone(), "animation"));
    }
    if let Some(d) = m.document() {
        return Some((d.file.id.0.clone(), "document"));
    }
    None
}

fn button_from(v: &serde_json::Value) -> Option<InlineKeyboardButton> {
    let text = v.get("text")?.as_str()?.to_string();
    if let Some(url) = v.get("url").and_then(|u| u.as_str()) {
        return Some(InlineKeyboardButton::url(text, url.parse().ok()?));
    }
    None
}

/// Build an inline keyboard from a greeting's `*_btns` jsonb value. Accepts a
/// flat list of `{text,url}` objects (two per row) or an array of rows.
pub fn greeting_buttons(btns: Option<&serde_json::Value>) -> Option<InlineKeyboardMarkup> {
    let arr = btns?.as_array()?;
    let mut rows: Vec<Vec<InlineKeyboardButton>> = Vec::new();
    if arr.iter().all(|v| v.is_array()) {
        for row in arr {
            let buttons: Vec<InlineKeyboardButton> = row
                .as_array()
                .map(|r| r.iter().filter_map(button_from).collect())
                .unwrap_or_default();
            if !buttons.is_empty() {
                rows.push(buttons);
            }
        }
    } else {
        let mut cur: Vec<InlineKeyboardButton> = Vec::new();
        for b in arr {
            if let Some(btn) = button_from(b) {
                cur.push(btn);
                if cur.len() == 2 {
                    rows.push(std::mem::take(&mut cur));
                }
            }
        }
        if !cur.is_empty() {
            rows.push(cur);
        }
    }
    if rows.is_empty() {
        None
    } else {
        Some(InlineKeyboardMarkup::new(rows))
    }
}

/// Send a greeting (text, optional media, optional inline keyboard).
pub async fn send_greeting(
    bot: &Bot,
    chat_id: ChatId,
    text: &str,
    file_id: Option<&str>,
    media_type: Option<i64>,
    btns: Option<&serde_json::Value>,
) -> Result<Message, teloxide::RequestError> {
    let kb = greeting_buttons(btns);
    match (file_id, media_type) {
        (Some(fid), Some(1)) => {
            let mut req = bot.send_photo(chat_id, InputFile::file_id(FileId(fid.to_string())));
            if !text.is_empty() {
                req = req.caption(text);
            }
            if let Some(k) = kb {
                req = req.reply_markup(k);
            }
            req.await
        }
        (Some(fid), Some(2)) => {
            let mut req = bot.send_video(chat_id, InputFile::file_id(FileId(fid.to_string())));
            if !text.is_empty() {
                req = req.caption(text);
            }
            if let Some(k) = kb {
                req = req.reply_markup(k);
            }
            req.await
        }
        (Some(fid), Some(3)) => {
            let mut req = bot.send_animation(chat_id, InputFile::file_id(FileId(fid.to_string())));
            if !text.is_empty() {
                req = req.caption(text);
            }
            if let Some(k) = kb {
                req = req.reply_markup(k);
            }
            req.await
        }
        (Some(fid), Some(_)) => {
            let mut req = bot.send_document(chat_id, InputFile::file_id(FileId(fid.to_string())));
            if !text.is_empty() {
                req = req.caption(text);
            }
            if let Some(k) = kb {
                req = req.reply_markup(k);
            }
            req.await
        }
        _ => {
            let mut req = bot.send_message(chat_id, text);
            if let Some(k) = kb {
                req = req.reply_markup(k);
            }
            req.await
        }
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
    let reply = msg.reply_to_message();
    let media = reply.and_then(media_of);
    let raw = if !rest.is_empty() {
        rest
    } else if let Some(rep) = reply {
        rep.text()
            .or_else(|| rep.caption())
            .unwrap_or("")
            .to_string()
    } else {
        String::new()
    };
    let (content, buttons) = parse_buttons(&raw);
    if content.is_empty() && media.is_none() {
        util::send_t(&bot, &state, &msg, "note_usage", &[]).await?;
        return Ok(());
    }
    let name = name.to_lowercase();
    let (file_id, msg_type) = match &media {
        Some((fid, kind)) => {
            let t = match *kind {
                "photo" => 1,
                "video" => 2,
                "animation" => 3,
                _ => 4,
            };
            (Some(fid.as_str()), Some(t))
        }
        None => (None, None),
    };
    repo::notes::save_media(
        &state.pool,
        msg.chat.id.0,
        &name,
        &content,
        file_id,
        msg_type,
        buttons.as_ref(),
    )
    .await?;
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
            if text.trim().is_empty() && n.file_id.is_none() {
                util::send_t(&bot, &state, &msg, "note_not_found", &[&util::esc(&name)]).await?;
                return Ok(());
            }
            send_greeting(
                &bot,
                msg.chat.id,
                &text,
                n.file_id.as_deref(),
                n.msg_type,
                n.buttons.as_ref(),
            )
            .await?;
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
    let reply = msg.reply_to_message();
    let media = reply.and_then(media_of);
    let raw = if !rest.is_empty() {
        rest
    } else if let Some(rep) = reply {
        rep.text()
            .or_else(|| rep.caption())
            .unwrap_or("")
            .to_string()
    } else {
        String::new()
    };
    let (reply_text, buttons) = parse_buttons(&raw);
    if keyword.is_empty() || (reply_text.is_empty() && media.is_none()) {
        util::send_t(&bot, &state, &msg, "filter_usage", &[]).await?;
        return Ok(());
    }
    let keyword = keyword.to_lowercase();
    let (file_id, msg_type) = match &media {
        Some((fid, kind)) => {
            let t = match *kind {
                "photo" => 1,
                "video" => 2,
                "animation" => 3,
                _ => 4,
            };
            (Some(fid.as_str()), Some(t))
        }
        None => (None, None),
    };
    repo::filters::save_media(
        &state.pool,
        msg.chat.id.0,
        &keyword,
        &reply_text,
        file_id,
        msg_type,
        buttons.as_ref(),
        false,
    )
    .await?;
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
            if r.private.unwrap_or(false) {
                let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
                if !util::is_admin(&bot, &state, msg.chat.id.0, uid).await {
                    util::send_t(&bot, &state, &msg, "rules_private", &[]).await?;
                    return Ok(());
                }
            }
            let text = r.rules.unwrap_or_default();
            let mut req = bot.send_message(msg.chat.id, text);
            if let Some(kb) = r.rules_btn.as_deref().and_then(rules_keyboard) {
                req = req.reply_markup(kb);
            }
            req.await?;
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
    let chat_id = msg.chat.id.0;
    let text = util::args_of(&msg);
    let media = msg.reply_to_message().and_then(media_of);
    if let Some((file_id, kind)) = media {
        repo::greetings::set_media(&state.pool, chat_id, "welcome", &file_id, kind).await?;
        if !text.is_empty() {
            repo::greetings::set_welcome(&state.pool, chat_id, &text).await?;
        }
        util::send_t(&bot, &state, &msg, "welcome_media_set", &[kind]).await?;
        return Ok(());
    }
    if text.is_empty() {
        util::send_t(&bot, &state, &msg, "greeting_usage", &[]).await?;
        return Ok(());
    }
    repo::greetings::set_welcome(&state.pool, chat_id, &text).await?;
    util::send_t(&bot, &state, &msg, "welcome_set", &[]).await?;
    Ok(())
}

pub async fn resetwelcome(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::greetings::reset_welcome(&state.pool, msg.chat.id.0).await?;
    repo::greetings::clear_media(&state.pool, msg.chat.id.0, "welcome").await?;
    util::send_t(&bot, &state, &msg, "welcome_reset", &[]).await?;
    Ok(())
}

pub async fn setgoodbye(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let chat_id = msg.chat.id.0;
    let text = util::args_of(&msg);
    let media = msg.reply_to_message().and_then(media_of);
    if let Some((file_id, kind)) = media {
        repo::greetings::set_media(&state.pool, chat_id, "goodbye", &file_id, kind).await?;
        if !text.is_empty() {
            repo::greetings::set_goodbye(&state.pool, chat_id, &text).await?;
        }
        util::send_t(&bot, &state, &msg, "goodbye_media_set", &[kind]).await?;
        return Ok(());
    }
    if text.is_empty() {
        util::send_t(&bot, &state, &msg, "greeting_usage", &[]).await?;
        return Ok(());
    }
    repo::greetings::set_goodbye(&state.pool, chat_id, &text).await?;
    util::send_t(&bot, &state, &msg, "goodbye_set", &[]).await?;
    Ok(())
}

pub async fn resetgoodbye(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::greetings::reset_goodbye(&state.pool, msg.chat.id.0).await?;
    repo::greetings::clear_media(&state.pool, msg.chat.id.0, "goodbye").await?;
    util::send_t(&bot, &state, &msg, "goodbye_reset", &[]).await?;
    Ok(())
}

/// `/welcomebtn [welcome|goodbye] [add <label> | <url> | remove <n> | clear]`
/// manages the inline buttons under a greeting.
pub async fn welcomebtn(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let chat_id = msg.chat.id.0;
    let args = util::args_of(&msg);
    let (first, rest) = split_first(&args);
    let (kind, rest) = match first.to_ascii_lowercase().as_str() {
        "welcome" => ("welcome", rest),
        "goodbye" => ("goodbye", rest),
        _ => ("welcome", args.clone()),
    };
    let (action, payload) = split_first(&rest);
    let g = repo::greetings::get(&state.pool, chat_id).await?;
    let current: Vec<serde_json::Value> = g
        .as_ref()
        .and_then(|g| {
            if kind == "welcome" {
                g.welcome_btns.as_ref()
            } else {
                g.goodbye_btns.as_ref()
            }
        })
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    match action.to_ascii_lowercase().as_str() {
        "" | "list" => {
            if current.is_empty() {
                util::send_t(&bot, &state, &msg, "welcomebtn_none", &[kind]).await?;
            } else {
                let lang = util::lang_for(&state, &msg).await;
                let mut out = crate::i18n::tf(&lang, "welcomebtn_header", &[kind]);
                for (i, b) in current.iter().enumerate() {
                    out.push_str(&format!(
                        "\n{}. {} → {}",
                        i + 1,
                        b.get("text").and_then(|t| t.as_str()).unwrap_or("?"),
                        b.get("url").and_then(|u| u.as_str()).unwrap_or("?")
                    ));
                }
                bot.send_message(msg.chat.id, out).await?;
            }
        }
        "clear" => {
            repo::greetings::set_buttons(&state.pool, chat_id, kind, &serde_json::json!([]))
                .await?;
            util::send_t(&bot, &state, &msg, "welcomebtn_cleared", &[kind]).await?;
        }
        "add" => {
            let Some((label, url)) = payload.split_once('|') else {
                util::send_t(&bot, &state, &msg, "welcomebtn_usage", &[]).await?;
                return Ok(());
            };
            let label = label.trim();
            let url = url.trim();
            if label.is_empty() || !(url.starts_with("https://") || url.starts_with("http://")) {
                util::send_t(&bot, &state, &msg, "welcomebtn_usage", &[]).await?;
                return Ok(());
            }
            if current.len() >= 8 {
                util::send_t(&bot, &state, &msg, "welcomebtn_full", &[]).await?;
                return Ok(());
            }
            let mut next = current;
            next.push(serde_json::json!({"text": label, "url": url}));
            repo::greetings::set_buttons(&state.pool, chat_id, kind, &serde_json::json!(next))
                .await?;
            util::send_t(&bot, &state, &msg, "welcomebtn_added", &[label]).await?;
        }
        "remove" | "del" => {
            let Ok(idx) = payload.trim().parse::<usize>() else {
                util::send_t(&bot, &state, &msg, "welcomebtn_usage", &[]).await?;
                return Ok(());
            };
            if idx == 0 || idx > current.len() {
                util::send_t(
                    &bot,
                    &state,
                    &msg,
                    "welcomebtn_remove_none",
                    &[&idx.to_string()],
                )
                .await?;
                return Ok(());
            }
            let mut next = current;
            next.remove(idx - 1);
            repo::greetings::set_buttons(&state.pool, chat_id, kind, &serde_json::json!(next))
                .await?;
            util::send_t(
                &bot,
                &state,
                &msg,
                "welcomebtn_removed",
                &[&idx.to_string()],
            )
            .await?;
        }
        _ => util::send_t(&bot, &state, &msg, "welcomebtn_usage", &[]).await?,
    }
    Ok(())
}

/// Delete a greeting message after `secs` seconds (0 = keep it).
fn schedule_delete(bot: &Bot, chat_id: ChatId, msg_id: teloxide::types::MessageId, secs: i32) {
    if secs <= 0 {
        return;
    }
    let bot = bot.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(secs as u64)).await;
        let _ = bot.delete_message(chat_id, msg_id).await;
    });
}

/// Pull `[btn] Label | https://url` lines out of saved text and turn them into
/// an inline keyboard. Returns the remaining text and the buttons.
pub fn parse_buttons(content: &str) -> (String, Option<serde_json::Value>) {
    let mut text_lines: Vec<&str> = Vec::new();
    let mut buttons: Vec<serde_json::Value> = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("[btn] ")
            && let Some((label, url)) = rest.split_once('|')
        {
            let label = label.trim();
            let url = url.trim();
            if !label.is_empty() && (url.starts_with("https://") || url.starts_with("http://")) {
                buttons.push(serde_json::json!({"text": label, "url": url}));
                continue;
            }
        }
        text_lines.push(line);
    }
    let text = text_lines.join("\n").trim().to_string();
    let buttons = if buttons.is_empty() {
        None
    } else {
        Some(serde_json::json!(buttons))
    };
    (text, buttons)
}

/// Build a one-button keyboard from `Label | url` (or a bare URL).
pub fn rules_keyboard(btn: &str) -> Option<InlineKeyboardMarkup> {
    let (label, url) = match btn.split_once('|') {
        Some((l, u)) => (l.trim().to_string(), u.trim().to_string()),
        None => ("Rules".to_string(), btn.trim().to_string()),
    };
    let url = url.parse().ok()?;
    Some(InlineKeyboardMarkup::new(vec![vec![
        InlineKeyboardButton::url(label, url),
    ]]))
}

/// Send the welcome configured for this chat (text, media, buttons).
pub async fn deliver_welcome(
    bot: &Bot,
    state: &BotState,
    msg: &Message,
    g: &repo::greetings::Greeting,
) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    let chat_title = util::esc(msg.chat.title().unwrap_or(""));
    let member_name = msg
        .new_chat_members()
        .and_then(|v| v.first())
        .map(|u| util::esc(&u.first_name))
        .unwrap_or_default();
    let raw = g.welcome_text.clone().unwrap_or_default();
    if raw.trim().is_empty() && g.welcome_file_id.is_none() {
        return Ok(());
    }
    let text = raw
        .replace("{chat}", &chat_title)
        .replace("{name}", &member_name)
        .replace("{user}", &member_name);
    let sent = send_greeting(
        bot,
        msg.chat.id,
        &text,
        g.welcome_file_id.as_deref(),
        g.welcome_type,
        g.welcome_btns.as_ref(),
    )
    .await?;
    let delay = repo::greetings::delete_after(&state.pool, chat_id, "welcome")
        .await
        .unwrap_or(0);
    schedule_delete(bot, msg.chat.id, sent.id, delay);
    if repo::features_extra::greeting_flag(&state.pool, chat_id, "welcome_clean_old")
        .await
        .unwrap_or(false)
    {
        if let Ok(Some(old)) =
            repo::features_extra::greeting_last_msg(&state.pool, chat_id, "welcome").await
            && old != sent.id.0 as i64
        {
            let _ = bot
                .delete_message(msg.chat.id, teloxide::types::MessageId(old as i32))
                .await;
        }
        let _ = repo::features_extra::greeting_set_last_msg(
            &state.pool,
            chat_id,
            "welcome",
            sent.id.0 as i64,
        )
        .await;
    }
    Ok(())
}

/// Watcher: new members → welcome message (if enabled).
pub async fn on_join(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    if let Ok(Some(g)) = repo::greetings::get(&state.pool, chat_id).await
        && g.welcome_enabled.unwrap_or(false)
    {
        deliver_welcome(&bot, &state, &msg, &g).await?;
    }
    Ok(())
}

/// Watcher: member left → goodbye message (if enabled).
pub async fn on_leave(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let chat_id = msg.chat.id.0;
    if let Some(left) = msg.left_chat_member() {
        let _ = repo::chat_members::remove(&state.pool, chat_id, left.id.0 as i64).await;
        util::log_join_leave(
            &bot,
            &state,
            chat_id,
            format!("[leave] {} ({})", util::esc(&left.first_name), left.id.0),
        )
        .await;
    }
    if let Ok((true, _)) = repo::ferris::cleaner_get(&state.pool, chat_id).await {
        let _ = bot.delete_message(msg.chat.id, msg.id).await;
        return Ok(());
    }
    if let Ok(Some(g)) = repo::greetings::get(&state.pool, chat_id).await
        && g.goodbye_enabled.unwrap_or(false)
        && (g
            .goodbye_text
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || g.goodbye_file_id.is_some())
    {
        let name = msg
            .left_chat_member()
            .map(|u| util::esc(&u.first_name))
            .unwrap_or_default();
        let text = g
            .goodbye_text
            .clone()
            .unwrap_or_default()
            .replace("{name}", &name)
            .replace("{user}", &name);
        let sent = send_greeting(
            &bot,
            msg.chat.id,
            &text,
            g.goodbye_file_id.as_deref(),
            g.goodbye_type,
            g.goodbye_btns.as_ref(),
        )
        .await?;
        let delay = repo::greetings::delete_after(&state.pool, chat_id, "goodbye")
            .await
            .unwrap_or(0);
        schedule_delete(&bot, msg.chat.id, sent.id, delay);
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
            send_greeting(
                &bot,
                msg.chat.id,
                &formatted,
                n.file_id.as_deref(),
                n.msg_type,
                n.buttons.as_ref(),
            )
            .await?;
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
                && (f.filter_reply.as_deref().is_some_and(|r| !r.is_empty()) || f.file_id.is_some())
            {
                send_greeting(
                    &bot,
                    msg.chat.id,
                    f.filter_reply.as_deref().unwrap_or(""),
                    f.file_id.as_deref(),
                    f.msg_type,
                    f.buttons.as_ref(),
                )
                .await?;
                break;
            }
        }
    }
    Ok(())
}
