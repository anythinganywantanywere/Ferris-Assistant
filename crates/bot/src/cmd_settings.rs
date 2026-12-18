//! Settings panel, backup export/import and the weekly backup payload.
//!
//! Split out of `cmd_ferris.rs` to keep that module focused on moderation and
//! team commands.

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::Me;

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

pub async fn settings(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let cid = msg.chat.id.0;
    let chat = repo::chats::get(&state.pool, cid).await?;
    let lang = chat
        .and_then(|c| c.language)
        .unwrap_or_else(|| "en".to_string());
    let warn = repo::warns::settings(&state.pool, cid).await?;
    let warn_limit = warn.as_ref().and_then(|s| s.warn_limit).unwrap_or(3);
    let warn_mode = warn
        .and_then(|s| s.warn_mode)
        .unwrap_or_else(|| "mute".to_string());
    let captcha = repo::captcha::enabled(&state.pool, cid)
        .await
        .unwrap_or(false);
    let flood = repo::antiflood::get(&state.pool, cid)
        .await?
        .and_then(|a| a.flood_limit)
        .unwrap_or(0);
    let locks = repo::locks::list_locked(&state.pool, cid).await?.len();
    let notes = repo::notes::list(&state.pool, cid).await?.len();
    let filters = repo::filters::list(&state.pool, cid).await?.len();
    let g = repo::greetings::get(&state.pool, cid).await?;
    let (welcome, goodbye) = g
        .map(|g| {
            (
                g.welcome_enabled.unwrap_or(false),
                g.goodbye_enabled.unwrap_or(false),
            )
        })
        .unwrap_or((false, false));
    let (svc, blue) = repo::ferris::cleaner_get(&state.pool, cid).await?;
    let snap = repo::settings_toggle::snapshot(&state.pool, cid).await?;
    let mut lines = vec![
        format!("language: {lang}"),
        format!("warn_limit: {warn_limit}"),
        format!("warn_mode: {warn_mode}"),
        format!("captcha: {captcha}"),
        format!("flood_limit: {flood}"),
        format!("locks: {locks}"),
        format!("notes: {notes}"),
        format!("filters: {filters}"),
        format!("welcome: {welcome}"),
        format!("goodbye: {goodbye}"),
        format!("cleanservice: {svc}"),
        format!("cleanbluetext: {blue}"),
        String::new(),
        crate::i18n::t(&lang, "settings_toggles"),
    ];
    let mut rows: Vec<Vec<teloxide::types::InlineKeyboardButton>> = Vec::new();
    let mut cur: Vec<teloxide::types::InlineKeyboardButton> = Vec::new();
    for key in SETTING_KEYS {
        let v = setting_value(&snap, key);
        lines.push(format!("{}: {}", key, if v { "on" } else { "off" }));
        cur.push(teloxide::types::InlineKeyboardButton::callback(
            format!("{} {key}", if v { "✅" } else { "❌" }),
            format!("setg:{key}"),
        ));
        if cur.len() == 2 {
            rows.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    let text = lines.join("\n");
    bot.send_message(msg.chat.id, text)
        .reply_markup(teloxide::types::InlineKeyboardMarkup::new(rows))
        .await?;
    Ok(())
}

/// Switches shown by `/settings`; every one of them is honoured by a watcher.
const SETTING_KEYS: &[&str] = &[
    "welcome",
    "goodbye",
    "captcha",
    "cleanservice",
    "cleanbluetext",
    "antichannelpin",
    "cleanlinked",
    "privaterules",
    "autoapprove",
    "cleanwelcome",
    "cleangoodbye",
    "ephemeral",
    "nightmode",
    "digest",
    "probation",
    "aispam",
    "spamdb",
    "spamfilter",
];

/// Current value of one `/settings` switch from a single snapshot query.
fn setting_value(snap: &repo::Snapshot, key: &str) -> bool {
    match key {
        "welcome" => snap.welcome,
        "goodbye" => snap.goodbye,
        "autoapprove" => snap.autoapprove,
        "cleanwelcome" => snap.cleanwelcome,
        "cleangoodbye" => snap.cleangoodbye,
        "captcha" => snap.captcha,
        "cleanservice" => snap.cleanservice,
        "cleanbluetext" => snap.cleanbluetext,
        "antichannelpin" => snap.antichannelpin,
        "cleanlinked" => snap.cleanlinked,
        "privaterules" => snap.privaterules,
        "ephemeral" => snap.ephemeral,
        "nightmode" => snap.nightmode,
        "digest" => snap.digest,
        "probation" => snap.probation,
        "aispam" => snap.aispam,
        "spamdb" => snap.spamdb,
        "spamfilter" => snap.spamfilter,
        _ => false,
    }
}

/// Build the full chat backup (schema version 2).
pub async fn build_backup(
    pool: &ferris_db::PgPool,
    cid: i64,
) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
    let notes = repo::notes::list(pool, cid)
        .await?
        .into_iter()
        .map(|n| serde_json::json!({"name": n.note_name, "content": n.note_content}))
        .collect::<Vec<_>>();
    let filters = repo::filters::list(pool, cid)
        .await?
        .into_iter()
        .map(|f| serde_json::json!({"keyword": f.keyword, "reply": f.filter_reply}))
        .collect::<Vec<_>>();
    let rules = repo::rules::get(pool, cid).await?.and_then(|r| r.rules);
    let locks = repo::locks::list_locked(pool, cid)
        .await?
        .into_iter()
        .map(|l| l.lock_type)
        .collect::<Vec<_>>();
    let blacklist = repo::blacklists::list(pool, cid)
        .await?
        .into_iter()
        .map(|b| serde_json::json!({"word": b.word, "action": b.action, "reason": b.reason}))
        .collect::<Vec<_>>();
    let disable = repo::disable::list(pool, cid)
        .await?
        .into_iter()
        .map(|d| d.command)
        .collect::<Vec<_>>();
    let warn = repo::warns::settings(pool, cid).await?;

    let g = repo::greetings::get(pool, cid).await?;
    let greeting = |enabled: bool,
                    text: Option<String>,
                    file: Option<String>,
                    kind: Option<i64>,
                    btns: Option<serde_json::Value>| {
        serde_json::json!({
            "enabled": enabled,
            "text": text,
            "file_id": file,
            "type": kind,
            "buttons": btns,
        })
    };
    let (welcome, goodbye) = match g {
        Some(g) => (
            greeting(
                g.welcome_enabled.unwrap_or(false),
                g.welcome_text,
                g.welcome_file_id,
                g.welcome_type,
                g.welcome_btns,
            ),
            greeting(
                g.goodbye_enabled.unwrap_or(false),
                g.goodbye_text,
                g.goodbye_file_id,
                g.goodbye_type,
                g.goodbye_btns,
            ),
        ),
        None => (
            greeting(false, None, None, None, None),
            greeting(false, None, None, None, None),
        ),
    };

    let automod = repo::automod::get(pool, cid).await?;
    let automod_json = match automod {
        Some(a) => serde_json::json!({
            "enabled": a.enabled,
            "block_links": a.block_links,
            "block_forwards": a.block_forwards,
            "new_members_only": a.new_members_only,
            "new_member_days": a.new_member_days,
            "allowlist": a.domain_allowlist,
            "exempt": repo::automod::exempt_list(pool, cid).await?,
        }),
        None => serde_json::json!({"enabled": false}),
    };

    let captcha = repo::captcha::enabled(pool, cid).await.unwrap_or(false);
    let captcha_json = serde_json::json!({
        "enabled": captcha,
        "mode": repo::captcha_cfg::get_mode(pool, cid).await?,
        "timeout": repo::captcha_cfg::get_timeout(pool, cid).await?,
        "max_attempts": repo::captcha_cfg::get_max_attempts(pool, cid).await?,
        "failure_action": repo::captcha_cfg::get_failure_action(pool, cid).await?,
        "join_requests": repo::captcha_cfg::get_join_requests(pool, cid).await?,
    });

    let flood = repo::antiflood::get(pool, cid).await?;
    let antiflood_json = match flood {
        Some(f) => serde_json::json!({
            "limit": f.flood_limit,
            "action": f.action,
            "action_time": f.flood_action_time,
        }),
        None => serde_json::json!({"limit": 0}),
    };

    let logcats = repo::ferris_extra2::log_row(pool, cid).await?;
    let log_json = serde_json::json!({
        "channel": repo::logchannels::get(pool, cid).await?,
        "categories": logcats.map(|(_, s, a, u, au, r, o, w, j)| serde_json::json!({
            "settings": s, "admin": a, "user": u, "automated": au,
            "reports": r, "other": o, "warns": w, "joins": j,
        })),
    });

    let (mode, threshold, db_on, db_action, cas, lols, shared, ai) =
        repo::antispam_cfg::cfg(pool, cid).await?;
    let spam_json = serde_json::json!({
        "filter_mode": mode,
        "threshold": threshold,
        "db_enabled": db_on,
        "db_action": db_action,
        "cas": cas,
        "lols": lols,
        "shared": shared,
        "ai": ai,
    });

    let night = repo::night_mode::get(pool, cid).await?;
    let night_json = match night {
        Some((enabled, start, end, locks)) => serde_json::json!({
            "enabled": enabled, "start": start, "end": end, "locks": locks,
        }),
        None => serde_json::json!({"enabled": false}),
    };
    let (digest_on, digest_dest) = repo::ferris_extra2::digest_get(pool, cid).await?;
    let (probation_on, probation_secs) = repo::ferris_extra2::probation_get(pool, cid).await?;

    Ok(serde_json::json!({
        "version": 2,
        "chat_id": cid,
        "notes": notes,
        "filters": filters,
        "rules": rules,
        "locks": locks,
        "blacklist": blacklist,
        "disabled": disable,
        "warn_limit": warn.as_ref().and_then(|w| w.warn_limit),
        "warn_mode": warn.as_ref().and_then(|w| w.warn_mode.clone()),
        "welcome": welcome,
        "goodbye": goodbye,
        "automod": automod_json,
        "captcha": captcha_json,
        "antiflood": antiflood_json,
        "log": log_json,
        "spam": spam_json,
        "timezone": repo::ferris_extra2::timezone_get(pool, cid).await?,
        "nightmode": night_json,
        "digest": {"enabled": digest_on, "destination": digest_dest},
        "probation": {"enabled": probation_on, "duration": probation_secs},
        "ephemeral": repo::features_extra::ephemeral_enabled(pool, cid).await?,
    }))
}

pub async fn export(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let backup = build_backup(&state.pool, msg.chat.id.0).await?;
    let bytes = serde_json::to_vec_pretty(&backup)?;
    let lang = util::lang_for(&state, &msg).await;
    bot.send_document(
        msg.chat.id,
        teloxide::types::InputFile::memory(bytes).file_name("ferris-backup.json"),
    )
    .caption(crate::i18n::t(&lang, "export_ok"))
    .await?;
    Ok(())
}

/// Apply a backup (v1 or v2). Returns how many items were restored.
pub async fn apply_backup(
    pool: &ferris_db::PgPool,
    cid: i64,
    v: &serde_json::Value,
) -> Result<usize, Box<dyn std::error::Error + Send + Sync>> {
    let mut count = 0usize;
    if let Some(arr) = v.get("notes").and_then(|x| x.as_array()) {
        for n in arr {
            if let (Some(name), Some(content)) = (
                n.get("name").and_then(|x| x.as_str()),
                n.get("content").and_then(|x| x.as_str()),
            ) {
                repo::notes::save(pool, cid, &name.to_lowercase(), content).await?;
                count += 1;
            }
        }
    }
    if let Some(arr) = v.get("filters").and_then(|x| x.as_array()) {
        for f in arr {
            if let (Some(kw), Some(rep)) = (
                f.get("keyword").and_then(|x| x.as_str()),
                f.get("reply").and_then(|x| x.as_str()),
            ) {
                repo::filters::save(pool, cid, &kw.to_lowercase(), rep).await?;
                count += 1;
            }
        }
    }
    if let Some(rules) = v.get("rules").and_then(|x| x.as_str())
        && !rules.trim().is_empty()
    {
        repo::rules::set(pool, cid, rules).await?;
        count += 1;
    }
    if let Some(arr) = v.get("locks").and_then(|x| x.as_array()) {
        for l in arr {
            if let Some(t) = l.as_str()
                && crate::cmd_protect::LOCK_TYPES.contains(&t)
            {
                repo::locks::set(pool, cid, t, true).await?;
                count += 1;
            }
        }
    }
    if let Some(arr) = v.get("blacklist").and_then(|x| x.as_array()) {
        for b in arr {
            if let Some(word) = b.get("word").and_then(|x| x.as_str()) {
                repo::blacklists::add(
                    pool,
                    cid,
                    &word.to_lowercase(),
                    b.get("action").and_then(|x| x.as_str()),
                    b.get("reason").and_then(|x| x.as_str()),
                )
                .await?;
                count += 1;
            }
        }
    }
    // v1 greetings were plain strings.
    if let Some(w) = v.get("welcome").and_then(|x| x.as_str())
        && !w.is_empty()
    {
        repo::greetings::set_welcome(pool, cid, w).await?;
        count += 1;
    }
    if let Some(g) = v.get("goodbye").and_then(|x| x.as_str())
        && !g.is_empty()
    {
        repo::greetings::set_goodbye(pool, cid, g).await?;
        count += 1;
    }
    if let Some(limit) = v.get("warn_limit").and_then(|x| x.as_i64()) {
        repo::warns::set_limit(pool, cid, limit).await?;
        count += 1;
    }
    if let Some(mode) = v.get("warn_mode").and_then(|x| x.as_str()) {
        repo::warns::set_mode(pool, cid, mode).await?;
        count += 1;
    }
    if let Some(arr) = v.get("disabled").and_then(|x| x.as_array()) {
        for d in arr {
            if let Some(cmd) = d.as_str() {
                repo::disable::set(pool, cid, cmd, true).await?;
                count += 1;
            }
        }
    }

    // ---- v2 ----
    for (key, kind) in [("welcome", "welcome"), ("goodbye", "goodbye")] {
        let Some(g) = v.get(key).filter(|g| g.is_object()) else {
            continue;
        };
        if let Some(text) = g.get("text").and_then(|x| x.as_str())
            && !text.is_empty()
        {
            if kind == "welcome" {
                repo::greetings::set_welcome(pool, cid, text).await?;
            } else {
                repo::greetings::set_goodbye(pool, cid, text).await?;
            }
            count += 1;
        }
        if let (Some(file_id), Some(media_type)) = (
            g.get("file_id").and_then(|x| x.as_str()),
            g.get("type").and_then(|x| x.as_i64()),
        ) {
            let name = match media_type {
                1 => "photo",
                2 => "video",
                3 => "animation",
                _ => "document",
            };
            repo::greetings::set_media(pool, cid, kind, file_id, name).await?;
            count += 1;
        }
        if let Some(btns) = g.get("buttons").filter(|b| b.is_array()) {
            repo::greetings::set_buttons(pool, cid, kind, btns).await?;
            count += 1;
        }
    }

    if let Some(a) = v.get("automod").filter(|a| a.is_object()) {
        if let Some(on) = a.get("enabled").and_then(|x| x.as_bool()) {
            repo::automod::set(pool, cid, "enabled", on).await?;
            count += 1;
        }
        for field in ["block_links", "block_forwards", "new_members_only"] {
            if let Some(on) = a.get(field).and_then(|x| x.as_bool()) {
                repo::automod::set(pool, cid, field, on).await?;
                count += 1;
            }
        }
        if let Some(days) = a.get("new_member_days").and_then(|x| x.as_i64()) {
            repo::automod::set_days(pool, cid, days as i32).await?;
            count += 1;
        }
        if let Some(arr) = a.get("allowlist").and_then(|x| x.as_array()) {
            for d in arr.iter().filter_map(|x| x.as_str()) {
                repo::automod::allow_add(pool, cid, d).await?;
                count += 1;
            }
        }
        if let Some(arr) = a.get("exempt").and_then(|x| x.as_array()) {
            for uid in arr.iter().filter_map(|x| x.as_i64()) {
                repo::automod::exempt_add(pool, cid, uid, 0).await?;
                count += 1;
            }
        }
    }

    if let Some(c) = v.get("captcha").filter(|c| c.is_object()) {
        if let Some(on) = c.get("enabled").and_then(|x| x.as_bool()) {
            repo::captcha::set_enabled(pool, cid, on).await?;
            count += 1;
        }
        if let Some(mode) = c.get("mode").and_then(|x| x.as_str())
            && ["math", "text", "image"].contains(&mode)
        {
            repo::captcha_cfg::set_mode(pool, cid, mode).await?;
            count += 1;
        }
        if let Some(t) = c.get("timeout").and_then(|x| x.as_i64())
            && (1..=600).contains(&t)
        {
            repo::captcha_cfg::set_timeout(pool, cid, t as i32).await?;
            count += 1;
        }
        if let Some(n) = c.get("max_attempts").and_then(|x| x.as_i64())
            && (1..=3).contains(&n)
        {
            repo::captcha_cfg::set_max_attempts(pool, cid, n as i32).await?;
            count += 1;
        }
        if let Some(a) = c.get("failure_action").and_then(|x| x.as_str())
            && ["kick", "ban", "mute"].contains(&a)
        {
            repo::captcha_cfg::set_action(pool, cid, a).await?;
            count += 1;
        }
        if let Some(on) = c.get("join_requests").and_then(|x| x.as_bool()) {
            repo::captcha_cfg::set_join_requests(pool, cid, on).await?;
            count += 1;
        }
    }

    if let Some(f) = v.get("antiflood").filter(|f| f.is_object()) {
        if let Some(limit) = f.get("limit").and_then(|x| x.as_i64())
            && limit >= 0
        {
            repo::antiflood::set_limit(pool, cid, limit).await?;
            count += 1;
        }
        if let Some(action) = f.get("action").and_then(|x| x.as_str())
            && ["mute", "ban", "kick", "warn", "tban", "tmute"].contains(&action)
        {
            let time = f.get("action_time").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
            repo::antiflood::set_action(pool, cid, action, time).await?;
            count += 1;
        }
    }

    if let Some(l) = v.get("log").filter(|l| l.is_object()) {
        if let Some(ch) = l.get("channel").and_then(|x| x.as_i64()) {
            repo::logchannels::set(pool, cid, ch).await?;
            count += 1;
        }
        if let Some(cats) = l.get("categories").filter(|c| c.is_object()) {
            for cat in [
                "settings",
                "admin",
                "user",
                "automated",
                "reports",
                "other",
                "warns",
                "joins",
            ] {
                if let Some(on) = cats.get(cat).and_then(|x| x.as_bool()) {
                    repo::ferris_extra2::log_category_set(pool, cid, cat, on).await?;
                    count += 1;
                }
            }
        }
    }

    if let Some(s) = v.get("spam").filter(|s| s.is_object()) {
        let mode = s
            .get("filter_mode")
            .and_then(|x| x.as_str())
            .unwrap_or("off");
        let threshold = s.get("threshold").and_then(|x| x.as_f64()).unwrap_or(0.85);
        if ["off", "on", "dryrun"].contains(&mode) && (0.5..=1.0).contains(&threshold) {
            repo::antispam_cfg::set_filter(pool, cid, mode, threshold).await?;
            count += 1;
        }
        if let Some(db_on) = s.get("db_enabled").and_then(|x| x.as_bool()) {
            repo::antispam_cfg::spamdb_set(
                pool,
                cid,
                db_on,
                s.get("db_action").and_then(|x| x.as_str()).unwrap_or("ban"),
                s.get("cas").and_then(|x| x.as_bool()).unwrap_or(false),
                s.get("lols").and_then(|x| x.as_bool()).unwrap_or(false),
                s.get("shared").and_then(|x| x.as_bool()).unwrap_or(false),
            )
            .await?;
            count += 1;
        }
        if let Some(ai) = s.get("ai").and_then(|x| x.as_bool()) {
            repo::antispam_cfg::ai_set(pool, cid, ai).await?;
            count += 1;
        }
    }

    if let Some(tz) = v.get("timezone").and_then(|x| x.as_str())
        && !tz.is_empty()
    {
        repo::ferris_extra2::timezone_set(pool, cid, tz).await?;
        count += 1;
    }

    if let Some(n) = v.get("nightmode").filter(|n| n.is_object()) {
        let start = n.get("start").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let end = n.get("end").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let locks = n.get("locks").and_then(|x| x.as_str()).unwrap_or("");
        if (0..=1439).contains(&start) && (0..=1439).contains(&end) && !locks.is_empty() {
            repo::night_mode::set(pool, cid, start, end, locks).await?;
            count += 1;
        }
        if let Some(on) = n.get("enabled").and_then(|x| x.as_bool()) {
            repo::night_mode::set_enabled(pool, cid, on).await?;
            count += 1;
        }
    }

    if let Some(d) = v.get("digest").filter(|d| d.is_object()) {
        let dest = d.get("destination").and_then(|x| x.as_str());
        let dest = dest.filter(|x| ["", "group", "log"].contains(x));
        repo::ferris_extra2::digest_set(
            pool,
            cid,
            d.get("enabled").and_then(|x| x.as_bool()),
            dest,
        )
        .await?;
        count += 1;
    }

    if let Some(p) = v.get("probation").filter(|p| p.is_object()) {
        let secs = p.get("duration").and_then(|x| x.as_i64()).unwrap_or(86_400);
        if (3600..=2_592_000).contains(&secs) {
            repo::ferris_extra2::probation_set(
                pool,
                cid,
                p.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                secs as i32,
            )
            .await?;
            count += 1;
        }
    }

    if let Some(on) = v.get("ephemeral").and_then(|x| x.as_bool()) {
        repo::ferris_extra2::ephemeral_set(pool, cid, on).await?;
        count += 1;
    }
    Ok(count)
}

/// Download a JSON backup document sent to the chat.
async fn download_document(state: &BotState, file_id: &str) -> Option<String> {
    let token = state.cfg.bot_token.clone();
    let url = format!("https://api.telegram.org/bot{token}/getFile?file_id={file_id}");
    let v: serde_json::Value = reqwest::get(&url).await.ok()?.json().await.ok()?;
    let path = v.get("result")?.get("file_path")?.as_str()?;
    let file_url = format!("https://api.telegram.org/file/bot{token}/{path}");
    reqwest::get(&file_url).await.ok()?.text().await.ok()
}

pub async fn import(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let cid = msg.chat.id.0;
    let raw = if let Some(doc) = msg.document() {
        download_document(&state, &doc.file.id.0).await
    } else {
        let text = util::args_of(&msg);
        let text = if text.is_empty() {
            msg.reply_to_message()
                .and_then(|r| r.text().map(|s| s.to_string()))
                .unwrap_or_default()
        } else {
            text
        };
        if text.is_empty() { None } else { Some(text) }
    };
    let Some(raw) = raw else {
        util::send_t(&bot, &state, &msg, "import_usage", &[]).await?;
        return Ok(());
    };
    let cleaned = raw
        .trim()
        .trim_start_matches("<pre>")
        .trim_end_matches("</pre>");
    let Ok(v) = serde_json::from_str::<serde_json::Value>(cleaned) else {
        util::send_t(&bot, &state, &msg, "import_usage", &[]).await?;
        return Ok(());
    };
    let count = apply_backup(&state.pool, cid, &v).await?;
    util::send_t(&bot, &state, &msg, "import_ok", &[&count.to_string()]).await?;
    Ok(())
}
