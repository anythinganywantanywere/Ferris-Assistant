//! Core commands: /start, /ping, /id, /help, /lang.

use teloxide::prelude::*;
use teloxide::types::{InlineKeyboardButton, InlineKeyboardMarkup, ParseMode};

use crate::help_catalog;
use crate::state::BotState;
use crate::{HandlerResult, i18n, util};

pub async fn start(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let lang = util::lang_for(&state, &msg).await;
    let text = format!("{}\n\n{}", i18n::t(&lang, "start"), home_text(&lang));
    bot.send_message(msg.chat.id, text)
        .parse_mode(ParseMode::Html)
        .reply_markup(home_kb(&lang))
        .await?;
    Ok(())
}

pub async fn ping(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    util::send_t(&bot, &state, &msg, "ping", &[]).await?;
    Ok(())
}

pub async fn id(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg
        .from
        .as_ref()
        .map(|u| u.id.0.to_string())
        .unwrap_or_default();
    let cid = msg.chat.id.0.to_string();
    let mid = msg.id.0.to_string();
    util::send_t(&bot, &state, &msg, "id_format", &[&uid, &cid, &mid]).await?;
    Ok(())
}

const MODULE_META: &[(&str, &str)] = &[
    ("moderation", "Moderation"),
    ("content", "Content"),
    ("protection", "Protection"),
    ("admin", "Admin"),
    ("federation", "Federation"),
    ("extra", "Extra"),
    ("core", "Core"),
];

const PAGE: usize = 24;

fn module_title(key: &str) -> &'static str {
    MODULE_META
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, t)| *t)
        .unwrap_or("Help")
}

fn module_emoji(key: &str) -> &'static str {
    match key {
        "moderation" => "🛡",
        "content" => "📝",
        "protection" => "🔒",
        "admin" => "⚙️",
        "federation" => "🌐",
        "extra" => "🧰",
        "core" => "🏠",
        _ => "📌",
    }
}

fn home_text(lang: &str) -> String {
    let mut text = format!(
        "<b>{}</b>\n{}",
        i18n::t(lang, "help_header"),
        i18n::t(lang, "help_home_hint")
    );
    for (key, title) in MODULE_META {
        let n = help_catalog::by_module(key).len();
        text.push_str(&format!(
            "\n\n{} <b>{title}</b> ({n})\n{}",
            module_emoji(key),
            i18n::t(lang, &format!("help_{key}"))
        ));
    }
    text.push_str(&format!("\n\n{}", i18n::t(lang, "help_footer")));
    text
}

fn home_kb(lang: &str) -> InlineKeyboardMarkup {
    let mut rows: Vec<Vec<InlineKeyboardButton>> = Vec::new();
    let mut cur: Vec<InlineKeyboardButton> = Vec::new();
    for (key, title) in MODULE_META {
        cur.push(InlineKeyboardButton::callback(
            format!("{} {title}", module_emoji(key)),
            format!("help:{key}"),
        ));
        if cur.len() == 2 {
            rows.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    rows.push(vec![InlineKeyboardButton::callback(
        i18n::t(lang, "help_btn_close"),
        "help:close",
    )]);
    InlineKeyboardMarkup::new(rows)
}

fn nav_row(
    lang: &str,
    module: &str,
    page: usize,
    pages: usize,
) -> Option<Vec<InlineKeyboardButton>> {
    if pages <= 1 {
        return None;
    }
    let mut row = Vec::new();
    if page > 1 {
        row.push(InlineKeyboardButton::callback(
            i18n::t(lang, "help_btn_prev"),
            format!("help:{module}:{}", page - 1),
        ));
    }
    if page < pages {
        row.push(InlineKeyboardButton::callback(
            i18n::t(lang, "help_btn_next"),
            format!("help:{module}:{}", page + 1),
        ));
    }
    if row.is_empty() { None } else { Some(row) }
}

fn module_view(lang: &str, key: &str, page: usize) -> Option<(String, InlineKeyboardMarkup)> {
    let cmds = help_catalog::by_module(key);
    if cmds.is_empty() {
        return None;
    }
    let pages = cmds.len().div_ceil(PAGE);
    let page = page.clamp(1, pages);
    let title = module_title(key);
    let text = format!(
        "{} <b>{title}</b>\n{}\n\n{}\n{}",
        module_emoji(key),
        i18n::t(lang, &format!("help_{key}")),
        i18n::tf(
            lang,
            "help_module_page",
            &[
                &page.to_string(),
                &pages.to_string(),
                &cmds.len().to_string()
            ]
        ),
        i18n::t(lang, "help_module_hint")
    );
    let slice = &cmds[(page - 1) * PAGE..(page * PAGE).min(cmds.len())];
    let mut rows: Vec<Vec<InlineKeyboardButton>> = Vec::new();
    let mut cur = Vec::new();
    for c in slice {
        cur.push(InlineKeyboardButton::callback(
            c.name,
            format!("cmd:{}", c.name),
        ));
        if cur.len() == 2 {
            rows.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    if let Some(row) = nav_row(lang, key, page, pages) {
        rows.push(row);
    }
    rows.push(vec![
        InlineKeyboardButton::callback(i18n::t(lang, "help_btn_back"), "help:home"),
        InlineKeyboardButton::callback(i18n::t(lang, "help_btn_close"), "help:close"),
    ]);
    Some((text, InlineKeyboardMarkup::new(rows)))
}

fn command_view(lang: &str, name: &str) -> Option<(String, InlineKeyboardMarkup)> {
    let c = help_catalog::find(name)?;
    let cmds = help_catalog::by_module(c.module);
    let idx = cmds.iter().position(|x| x.name == c.name).unwrap_or(0);
    let page = idx / PAGE + 1;
    let title = module_title(c.module);
    let mut tips: Vec<String> = Vec::new();
    if c.usage.contains("(or reply)") {
        tips.push(i18n::t(lang, "help_tip_reply"));
    }
    if c.usage.contains('[') {
        tips.push(i18n::t(lang, "help_tip_optional"));
    }
    if c.usage.contains('<') {
        tips.push(i18n::t(lang, "help_tip_replace"));
    }
    if tips.is_empty() {
        tips.push(i18n::t(lang, "help_tip_none"));
    }
    let tips_txt = tips
        .iter()
        .map(|t| format!("• {t}"))
        .collect::<Vec<_>>()
        .join("\n");
    let text = format!(
        "{} <b>/{name}</b>\n{desc}\n\n<b>{usage_t}</b>\n<code>{usage}</code>\n\n<b>{example_t}</b>\n<code>{example}</code>\n\n{tips_t}\n{tips_txt}\n\n{module_t}: {title} ({count})",
        module_emoji(c.module),
        desc = util::esc(help_catalog::desc(lang, c)),
        usage_t = i18n::t(lang, "help_cmd_usage"),
        usage = util::esc(c.usage),
        example_t = i18n::t(lang, "help_example_title"),
        example = util::esc(c.example),
        tips_t = i18n::t(lang, "help_tip_title"),
        module_t = i18n::t(lang, "help_cmd_module"),
        count = cmds.len()
    );
    let mut rows = vec![
        vec![
            InlineKeyboardButton::callback(
                i18n::t(lang, "help_btn_back"),
                format!("help:{}:{page}", c.module),
            ),
            InlineKeyboardButton::callback(i18n::t(lang, "help_btn_menu"), "help:home"),
        ],
        vec![InlineKeyboardButton::callback(
            i18n::t(lang, "help_btn_close"),
            "help:close",
        )],
    ];
    if is_runnable(c.name) && !c.usage.contains('<') && !c.usage.contains('[') {
        rows.insert(
            0,
            vec![InlineKeyboardButton::callback(
                i18n::t(lang, "help_btn_run"),
                format!("run:{}", c.name),
            )],
        );
    }
    let kb = InlineKeyboardMarkup::new(rows);
    Some((text, kb))
}

async fn chat_lang(state: &BotState, chat_id: i64) -> String {
    let enabled = &state.cfg.enabled_locales;
    match ferris_db::repo::chats::get(&state.pool, chat_id)
        .await
        .ok()
        .flatten()
        .and_then(|c| c.language)
    {
        Some(l) if enabled.iter().any(|e| e.eq_ignore_ascii_case(&l)) => l,
        _ => "en".to_string(),
    }
}

pub async fn help(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let lang = util::lang_for(&state, &msg).await;
    let arg = util::args_of(&msg).to_lowercase();
    if arg.is_empty() {
        let text = home_text(&lang);
        bot.send_message(msg.chat.id, text)
            .parse_mode(ParseMode::Html)
            .reply_markup(home_kb(&lang))
            .await?;
        return Ok(());
    }
    if let Some((key, _)) = MODULE_META
        .iter()
        .find(|(k, t)| *k == arg || t.eq_ignore_ascii_case(&arg))
        && let Some((text, kb)) = module_view(&lang, key, 1)
    {
        bot.send_message(msg.chat.id, text)
            .parse_mode(ParseMode::Html)
            .reply_markup(kb)
            .await?;
        return Ok(());
    }
    if let Some((text, kb)) = command_view(&lang, arg.trim_start_matches('/')) {
        bot.send_message(msg.chat.id, text)
            .parse_mode(ParseMode::Html)
            .reply_markup(kb)
            .await?;
        return Ok(());
    }
    let hits = help_catalog::search_lang(&lang, &arg);
    if !hits.is_empty() {
        let rows: Vec<Vec<InlineKeyboardButton>> = hits
            .chunks(2)
            .map(|chunk| {
                chunk
                    .iter()
                    .map(|c| InlineKeyboardButton::callback(c.name, format!("cmd:{}", c.name)))
                    .collect()
            })
            .collect();
        let text = i18n::tfn(&lang, "help_search_title", &[("q", &util::esc(&arg))]);
        bot.send_message(msg.chat.id, text)
            .parse_mode(ParseMode::Html)
            .reply_markup(InlineKeyboardMarkup::new(rows))
            .await?;
        return Ok(());
    }
    util::send_t(&bot, &state, &msg, "help_module_not_found", &[]).await?;
    Ok(())
}

/// Callback handler for `help:*` (menu/module/pagination) and `cmd:*` (command detail).
pub async fn on_help_callback(bot: Bot, q: CallbackQuery, state: BotState) -> HandlerResult {
    crate::CALLBACKS_TOTAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some(data) = q.data.clone() else {
        return Ok(());
    };
    let Some(m) = q.message.clone() else {
        let _ = bot.answer_callback_query(q.id.clone()).await;
        return Ok(());
    };
    let chat_id = m.chat().id;
    let mid = m.id();
    let _ = bot.answer_callback_query(q.id.clone()).await;
    if data == "help:close" {
        let _ = bot.delete_message(chat_id, mid).await;
        return Ok(());
    }
    let lang = chat_lang(&state, chat_id.0).await;
    let (text, kb) = if data == "help:home" {
        (home_text(&lang), home_kb(&lang))
    } else if let Some(rest) = data.strip_prefix("help:") {
        let mut parts = rest.split(':');
        let key = parts.next().unwrap_or("");
        let page = parts
            .next()
            .and_then(|p| p.parse::<usize>().ok())
            .unwrap_or(1);
        match module_view(&lang, key, page) {
            Some(v) => v,
            None => (home_text(&lang), home_kb(&lang)),
        }
    } else if let Some(name) = data.strip_prefix("cmd:") {
        match command_view(&lang, name) {
            Some(v) => v,
            None => (home_text(&lang), home_kb(&lang)),
        }
    } else {
        return Ok(());
    };
    if let Err(err) = bot
        .edit_message_text(chat_id, mid, text)
        .parse_mode(ParseMode::Html)
        .reply_markup(kb)
        .await
    {
        tracing::debug!(%err, "help callback edit failed");
    }
    Ok(())
}

pub async fn lang(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let arg = util::args_of(&msg).to_lowercase();
    if arg.is_empty() {
        util::send_t(&bot, &state, &msg, "lang_usage", &[]).await?;
        return Ok(());
    }
    if !i18n::available().contains(&arg.as_str())
        || !state.cfg.enabled_locales.iter().any(|l| l == &arg)
    {
        util::send_t(&bot, &state, &msg, "lang_invalid", &[]).await?;
        return Ok(());
    }
    let chat_id = msg.chat.id.0;
    let user_id = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if chat_id > 0 {
        ferris_db::repo::users::upsert(&state.pool, user_id, None, None).await?;
        ferris_db::repo::users::set_language(&state.pool, user_id, &arg).await?;
    } else {
        if !util::is_admin(&bot, &state, chat_id, user_id).await {
            util::send_t(&bot, &state, &msg, "admin_only", &[]).await?;
            return Ok(());
        }
        ferris_db::repo::chats::upsert(&state.pool, chat_id, None).await?;
        ferris_db::repo::chats::set_language(&state.pool, chat_id, &arg).await?;
        state
            .cache
            .invalidate(&ferris_cache::data_key(
                "chatSettings",
                &[&chat_id.to_string()],
            ))
            .await
            .ok();
    }
    util::invalidate_lang_cache(chat_id);
    util::invalidate_lang_cache(user_id);
    util::send_t(&bot, &state, &msg, "lang_set", &[&arg]).await?;
    Ok(())
}

/// Commands that are safe to run from a help card: no arguments, read-only.
/// The Run button is shown only for these, so it never silently does nothing.
pub const RUNNABLE: &[&str] = &[
    "start",
    "ping",
    "id",
    "help",
    "commands",
    "extend",
    "about",
    "donate",
    "stat",
    "stats",
    "runs",
    "botstats",
    "chatinfo",
    "top",
    "rank",
    "notes",
    "filters",
    "rules",
    "locks",
    "locktypes",
    "blacklists",
    "flood",
    "disabled",
    "adminlist",
    "banlist",
    "reports",
    "chatlist",
    "logchannel",
    "settings",
    "reactions",
    "gbanlist",
    "fbanlist",
    "chatfed",
    "fedadmins",
    "fedstat",
    "fedrules",
    "fedsubs",
    "myfeds",
    "approval",
    "approved",
    "teamusers",
    "backup",
    "greet",
    "nightmode",
    "digest",
    "probation",
    "automod",
    "logcategories",
    "spamsamples",
    "captchapending",
    "timezone",
    "captcha",
];

/// True when the help card may offer a Run button for `name`.
pub fn is_runnable(name: &str) -> bool {
    RUNNABLE.contains(&name)
}

/// Handlers that need the bot's `Me`; fetched once when the button is pressed.
const NEEDS_ME: &[&str] = &[
    "settings",
    "banlist",
    "fbanlist",
    "reports",
    "backup",
    "greet",
    "nightmode",
    "digest",
    "probation",
    "automod",
    "logcategories",
    "spamsamples",
    "timezone",
    "captcha",
];

/// Callback `run:<name>`: run a no-argument command from the help card.
pub async fn on_run_callback(bot: Bot, q: CallbackQuery, state: BotState) -> HandlerResult {
    crate::CALLBACKS_TOTAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some(name) = q.data.as_deref().and_then(|d| d.strip_prefix("run:")) else {
        return Ok(());
    };
    if !is_runnable(name) {
        let _ = bot
            .answer_callback_query(q.id.clone())
            .text("This command needs arguments — see the usage above.")
            .await;
        return Ok(());
    }
    let Some(m) = q
        .message
        .as_ref()
        .and_then(|m| m.regular_message())
        .cloned()
    else {
        return Ok(());
    };
    let _ = bot.answer_callback_query(q.id.clone()).await;
    let me = if NEEDS_ME.contains(&name) {
        bot.get_me().await.ok()
    } else {
        None
    };
    match name {
        "start" => start(bot, m, state).await,
        "ping" => ping(bot, m, state).await,
        "id" => id(bot, m, state).await,
        "help" => help(bot, m, state).await,
        "commands" => crate::cmd_extra::commands(bot, m, state).await,
        "extend" => crate::cmd_extra::extend(bot, m, state).await,
        "about" => crate::cmd_extra::about(bot, m, state).await,
        "donate" => crate::cmd_extra::donate(bot, m, state).await,
        "stat" => crate::cmd_extra::stat(bot, m, state).await,
        "runs" => crate::cmd_extra::runs(bot, m, state).await,
        "stats" => crate::cmd_ferris::stats(bot, m, state).await,
        "botstats" => crate::cmd_ferris::botstats(bot, m, state).await,
        "chatinfo" => crate::cmd_ferris::chatinfo(bot, m, state).await,
        "top" => crate::cmd_community::top(bot, m, state).await,
        "rank" => crate::cmd_community::rank(bot, m, state).await,
        "notes" => crate::cmd_content::notes(bot, m, state).await,
        "filters" => crate::cmd_content::filters(bot, m, state).await,
        "rules" => crate::cmd_content::rules(bot, m, state).await,
        "locks" => crate::cmd_protect::locks(bot, m, state).await,
        "locktypes" => crate::cmd_protect::locktypes(bot, m, state).await,
        "blacklists" => crate::cmd_protect::blacklists(bot, m, state).await,
        "flood" => crate::cmd_protect::flood(bot, m, state).await,
        "disabled" => crate::cmd_misc::disabled(bot, m, state).await,
        "adminlist" => crate::cmd_misc::adminlist(bot, m, state).await,
        "chatlist" => crate::cmd_ferris::chatlist(bot, m, state).await,
        "logchannel" => crate::cmd_mod::logchannel(bot, m, state).await,
        "reactions" => crate::cmd_ferris::reactions(bot, m, state).await,
        "gbanlist" => crate::cmd_ferris::gbanlist(bot, m, state).await,
        "chatfed" => crate::cmd_extra2::chatfed(bot, m, state).await,
        "fedadmins" => crate::cmd_extra2::fedadmins(bot, m, state).await,
        "fedstat" => crate::cmd_extra2::fedstat(bot, m, state).await,
        "fedrules" => crate::cmd_ferris::fedrules(bot, m, state).await,
        "fedsubs" => crate::cmd_extra2::fedsubs(bot, m, state).await,
        "myfeds" => crate::cmd_extra2::myfeds(bot, m, state).await,
        "approval" => crate::cmd_extra2::approval(bot, m, state).await,
        "approved" => crate::cmd_extra2::approved(bot, m, state).await,
        "teamusers" => crate::cmd_ferris::teamusers(bot, m, state).await,
        "captchapending" => crate::cmd_extra::captchapending(bot, m, state).await,
        "settings" => match me {
            Some(me) => crate::cmd_settings::settings(bot, m, state, me).await,
            None => Ok(()),
        },
        "banlist" => match me {
            Some(me) => crate::cmd_mod::banlist(bot, m, state, me).await,
            None => Ok(()),
        },
        "fbanlist" => match me {
            Some(me) => crate::cmd_fed::fbanlist(bot, m, state, me).await,
            None => Ok(()),
        },
        "reports" => match me {
            Some(me) => crate::cmd_misc::reports(bot, m, state, me).await,
            None => Ok(()),
        },
        "backup" => match me {
            Some(me) => crate::cmd_community::backup(bot, m, state, me).await,
            None => Ok(()),
        },
        "greet" => match me {
            Some(me) => crate::cmd_community::greet(bot, m, state, me).await,
            None => Ok(()),
        },
        "nightmode" => match me {
            Some(me) => crate::cmd_extra2::nightmode(bot, m, state, me).await,
            None => Ok(()),
        },
        "digest" => match me {
            Some(me) => crate::cmd_extra2::digest(bot, m, state, me).await,
            None => Ok(()),
        },
        "probation" => match me {
            Some(me) => crate::cmd_extra2::probation(bot, m, state, me).await,
            None => Ok(()),
        },
        "automod" => match me {
            Some(me) => crate::cmd_extra2::automod(bot, m, state, me).await,
            None => Ok(()),
        },
        "logcategories" => match me {
            Some(me) => crate::cmd_extra2::logcategories(bot, m, state, me).await,
            None => Ok(()),
        },
        "spamsamples" => match me {
            Some(me) => crate::cmd_extra2::spamsamples(bot, m, state, me).await,
            None => Ok(()),
        },
        "timezone" => match me {
            Some(me) => crate::cmd_extra2::timezone(bot, m, state, me).await,
            None => Ok(()),
        },
        "captcha" => match me {
            Some(me) => crate::cmd_protect::captcha(bot, m, state, me).await,
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

/// Inline mode: `@bot <query>` answers with matching command cards.
/// Requires inline mode to be enabled for the bot in BotFather.
pub async fn on_inline_query(bot: Bot, q: InlineQuery) -> HandlerResult {
    use teloxide::types::{
        InlineQueryResult, InlineQueryResultArticle, InputMessageContent, InputMessageContentText,
    };
    let query = q.query.trim().to_lowercase();
    let mut results: Vec<InlineQueryResult> = Vec::new();
    let cards: Vec<(&str, &str, String)> = if query.is_empty() {
        vec![
            ("help", "Ferris — command list", "/help".to_string()),
            ("ping", "Ping", "/ping".to_string()),
            ("stats", "Bot stats", "/stats".to_string()),
        ]
    } else {
        help_catalog::search(&query)
            .into_iter()
            .take(10)
            .map(|c| {
                (
                    c.name,
                    c.desc,
                    format!("/{} — {}\nUsage: {}", c.name, c.desc, c.usage),
                )
            })
            .collect()
    };
    for (id, title, text) in cards {
        results.push(InlineQueryResult::Article(InlineQueryResultArticle::new(
            id.to_string(),
            title.to_string(),
            InputMessageContent::Text(InputMessageContentText::new(text)),
        )));
    }
    let _ = bot.answer_inline_query(q.id, results).cache_time(30).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command card must be valid Telegram HTML: any `<` in the text has
    /// to open one of the tags Telegram accepts, otherwise the whole message is
    /// rejected and the user gets no reply at all.
    #[test]
    fn run_button_only_for_runnable_commands() {
        assert!(is_runnable("notes"));
        assert!(is_runnable("settings"));
        assert!(!is_runnable("ban"));
        assert!(!is_runnable("warn"));

        use teloxide::types::InlineKeyboardButtonKind;
        let has_run = |kb: &InlineKeyboardMarkup| {
            kb.inline_keyboard.iter().flatten().any(|b| {
                matches!(&b.kind, InlineKeyboardButtonKind::CallbackData(d) if d.starts_with("run:"))
            })
        };
        let (_, notes_kb) = command_view("en", "notes").expect("notes card");
        assert!(has_run(&notes_kb), "notes should offer Run");
        let (_, ban_kb) = command_view("en", "ban").expect("ban card");
        assert!(
            !has_run(&ban_kb),
            "ban takes arguments and must not offer Run"
        );
    }

    #[test]
    fn command_cards_use_only_supported_html_tags() {
        let allowed = [
            "b",
            "i",
            "u",
            "s",
            "code",
            "pre",
            "a",
            "blockquote",
            "tg-spoiler",
        ];
        for c in help_catalog::CATALOG {
            for lang in ["en", "id"] {
                let (text, _) = command_view(lang, c.name).expect("card");
                let mut rest = text.as_str();
                while let Some(i) = rest.find('<') {
                    let tail = &rest[i + 1..];
                    let end = tail.find('>').expect("unclosed tag");
                    let tag = &tail[..end];
                    let name = tag
                        .trim_start_matches('/')
                        .split_whitespace()
                        .next()
                        .unwrap_or("");
                    assert!(
                        allowed.contains(&name),
                        "{} ({lang}) renders unsupported tag <{tag}>",
                        c.name
                    );
                    rest = &tail[end + 1..];
                }
            }
        }
    }
}
