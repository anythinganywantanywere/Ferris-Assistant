//! Ferris Assistant command batch 2: rules/greetings/log/pins/admin helpers, approvals,
//! antiraid, federation extras, and module toggles.

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::{InputFile, Me};

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

async fn toggle_reply(
    bot: &Bot,
    state: &BotState,
    msg: &Message,
    name: &str,
    value: bool,
) -> Result<(), teloxide::RequestError> {
    util::send_t(
        bot,
        state,
        msg,
        "toggle_ok",
        &[name, if value { "on" } else { "off" }],
    )
    .await
}

pub async fn privaterules(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let v = repo::ferris_extra2::rules_toggle_private(&state.pool, msg.chat.id.0).await?;
    toggle_reply(&bot, &state, &msg, "privaterules", v).await?;
    Ok(())
}

pub async fn rulesbtn(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let t = util::args_of(&msg);
    if t.is_empty() {
        util::send_t(&bot, &state, &msg, "rulesbtn_usage", &[]).await?;
        return Ok(());
    }
    repo::ferris_extra2::rules_set_btn(&state.pool, msg.chat.id.0, Some(&t)).await?;
    util::send_t(&bot, &state, &msg, "rulesbtn_ok", &[]).await?;
    Ok(())
}

pub async fn resetrulesbutton(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::ferris_extra2::rules_set_btn(&state.pool, msg.chat.id.0, None).await?;
    util::send_t(&bot, &state, &msg, "rulesbtn_reset", &[]).await?;
    Ok(())
}

pub async fn autoapprove(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let v = repo::ferris_extra2::greeting_autoapprove(&state.pool, msg.chat.id.0).await?;
    toggle_reply(&bot, &state, &msg, "autoapprove", v).await?;
    Ok(())
}

pub async fn cleanwelcome(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let v = repo::ferris_extra2::greeting_cleanwelcome(&state.pool, msg.chat.id.0).await?;
    toggle_reply(&bot, &state, &msg, "cleanwelcome", v).await?;
    Ok(())
}

pub async fn cleangoodbye(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let v = repo::ferris_extra2::greeting_cleangoodbye(&state.pool, msg.chat.id.0).await?;
    toggle_reply(&bot, &state, &msg, "cleangoodbye", v).await?;
    Ok(())
}

pub async fn log_cmd(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    match repo::logchannels::get(&state.pool, msg.chat.id.0).await? {
        Some(c) => util::send_t(&bot, &state, &msg, "log_current", &[&c.to_string()]).await?,
        None => util::send_t(&bot, &state, &msg, "log_none", &[]).await?,
    }
    Ok(())
}

pub async fn logcategories(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    match repo::ferris_extra2::log_row(&state.pool, msg.chat.id.0).await? {
        Some((_ch, s, a, u, au, r, o, w)) => {
            let names = [
                ("settings", s),
                ("admin", a),
                ("user", u),
                ("automated", au),
                ("reports", r),
                ("other", o),
                ("warns", w),
            ];
            let text = names
                .iter()
                .map(|(n, v)| format!("{n}: {}", if *v { "on" } else { "off" }))
                .collect::<Vec<_>>()
                .join("\n");
            bot.send_message(msg.chat.id, text).await?;
        }
        None => util::send_t(&bot, &state, &msg, "log_none", &[]).await?,
    }
    Ok(())
}

pub async fn nolog(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    crate::cmd_mod::unsetlog(bot, msg, state, me).await
}

pub async fn antichannelpin(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let v = repo::ferris_extra2::pin_toggle(&state.pool, msg.chat.id.0, "anti_channel_pin").await?;
    toggle_reply(&bot, &state, &msg, "antichannelpin", v).await?;
    Ok(())
}

pub async fn cleanlinked(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let v = repo::ferris_extra2::pin_toggle(&state.pool, msg.chat.id.0, "clean_linked").await?;
    toggle_reply(&bot, &state, &msg, "cleanlinked", v).await?;
    Ok(())
}

pub async fn permapin(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let Some(rep) = msg.reply_to_message() else {
        util::send_t(&bot, &state, &msg, "pin_usage", &[]).await?;
        return Ok(());
    };
    bot.pin_chat_message(msg.chat.id, rep.id).await?;
    util::send_t(&bot, &state, &msg, "permapin_ok", &[]).await?;
    Ok(())
}

pub async fn admincache(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let prefix = format!("ferris:adminCache:{}:", msg.chat.id.0);
    let n = state.cache.invalidate_prefix(&prefix).await.unwrap_or(0);
    util::send_t(&bot, &state, &msg, "admincache_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn clearadmincache(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    admincache(bot, msg, state, me).await
}

pub async fn ephemeral(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let v = repo::ferris_extra2::toggle_enabled(&state.pool, "ephemeral_settings", msg.chat.id.0)
        .await?;
    toggle_reply(&bot, &state, &msg, "ephemeral", v).await?;
    Ok(())
}

pub async fn timezone(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    let tz = util::args_of(&msg);
    if tz.is_empty() {
        match repo::ferris_extra2::timezone_get(&state.pool, msg.chat.id.0).await? {
            Some(t) => {
                util::send_t(&bot, &state, &msg, "timezone_current", &[&util::esc(&t)]).await?
            }
            None => util::send_t(&bot, &state, &msg, "timezone_usage", &[]).await?,
        }
        return Ok(());
    }
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::ferris_extra2::timezone_set(&state.pool, msg.chat.id.0, &tz).await?;
    util::send_t(&bot, &state, &msg, "timezone_set", &[&util::esc(&tz)]).await?;
    Ok(())
}

pub async fn setgpic(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let Some(p) = msg
        .reply_to_message()
        .and_then(|r| r.photo())
        .and_then(|ps| ps.last())
    else {
        util::send_t(&bot, &state, &msg, "setgpic_usage", &[]).await?;
        return Ok(());
    };
    let input = InputFile::file_id(p.file.id.clone());
    bot.set_chat_photo(msg.chat.id, input).await?;
    util::send_t(&bot, &state, &msg, "setgpic_ok", &[]).await?;
    Ok(())
}

pub async fn approval(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::ferris_extra2::approved_list(&state.pool, msg.chat.id.0).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        "approval_count",
        &[&list.len().to_string()],
    )
    .await?;
    Ok(())
}

pub async fn approve(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let Some((uid, name)) = util::resolve_target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let by = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let reason = args
        .split_once(char::is_whitespace)
        .map(|(_, r)| r.trim())
        .unwrap_or("");
    let _ = repo::users::upsert(&state.pool, uid, None, Some(&name)).await;
    repo::ferris_extra2::approve(&state.pool, msg.chat.id.0, uid, by, reason).await?;
    util::send_t(&bot, &state, &msg, "approve_ok", &[&name]).await?;
    Ok(())
}

pub async fn unapprove(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let Some((uid, name)) = util::resolve_target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let ok = repo::ferris_extra2::unapprove(&state.pool, msg.chat.id.0, uid).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if ok { "unapprove_ok" } else { "unapprove_none" },
        &[&name],
    )
    .await?;
    Ok(())
}

pub async fn approved(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::ferris_extra2::approved_list(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "approved_empty", &[]).await?;
        return Ok(());
    }
    let text = list
        .iter()
        .map(|(u, r)| format!("<code>{u}</code> {}", util::esc(r)))
        .collect::<Vec<_>>()
        .join("\n");
    util::send_t(&bot, &state, &msg, "approved_list", &[&text]).await?;
    Ok(())
}

pub async fn unapproveall(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let n = repo::ferris_extra2::approved_clear(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "unapproveall_ok", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn antiraid(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    match repo::ferris_extra2::antiraid_get(&state.pool, msg.chat.id.0).await? {
        Some((rt, at, auto)) => {
            let text = format!(
                "raid_time: {}\nraid_action_time: {}\nauto_antiraid_threshold: {}",
                rt.unwrap_or(0),
                at.unwrap_or(0),
                auto.unwrap_or(0)
            );
            bot.send_message(msg.chat.id, text).await?;
        }
        None => util::send_t(&bot, &state, &msg, "antiraid_none", &[]).await?,
    }
    Ok(())
}

async fn antiraid_set_cmd(
    bot: Bot,
    msg: Message,
    state: BotState,
    me: Me,
    field: &str,
) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    match util::args_of(&msg).trim().parse::<i32>() {
        Ok(v) if (1..=86_400).contains(&v) => {
            repo::ferris_extra2::antiraid_set(&state.pool, msg.chat.id.0, field, v).await?;
            util::send_t(&bot, &state, &msg, "antiraid_set", &[field, &v.to_string()]).await?;
        }
        _ => util::send_t(&bot, &state, &msg, "antiraid_usage", &[]).await?,
    }
    Ok(())
}

pub async fn raidtime(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    antiraid_set_cmd(bot, msg, state, me, "raid_time").await
}
pub async fn raidactiontime(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    antiraid_set_cmd(bot, msg, state, me, "raid_action_time").await
}
pub async fn autoantiraid(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    antiraid_set_cmd(bot, msg, state, me, "auto_antiraid_threshold").await
}

pub async fn chatfed(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    crate::cmd_fed::fedinfo(bot, msg, state).await
}

pub async fn fedadmins(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let Some(fed_id) = repo::federations::chat_fed(&state.pool, msg.chat.id.0).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let list = repo::fed_extra::admins(&state.pool, &fed_id).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "fedadmins_empty", &[]).await?;
        return Ok(());
    }
    let ids = list
        .iter()
        .map(|u| format!("<code>{u}</code>"))
        .collect::<Vec<_>>()
        .join(", ");
    util::send_t(&bot, &state, &msg, "fedadmins_list", &[&ids]).await?;
    Ok(())
}

pub async fn feddemoteme(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let Some(fed_id) = repo::federations::chat_fed(&state.pool, msg.chat.id.0).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let ok = repo::fed_extra::remove_admin(&state.pool, &fed_id, uid).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if ok {
            "feddemoteme_ok"
        } else {
            "feddemote_none"
        },
        &["you"],
    )
    .await?;
    Ok(())
}

async fn fed_toggle_cmd(bot: Bot, msg: Message, state: BotState, col: &str) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let Some(fed_id) = repo::federations::by_owner(&state.pool, uid).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let v = repo::ferris_extra2::fed_toggle(&state.pool, &fed_id, col).await?;
    toggle_reply(&bot, &state, &msg, col, v).await?;
    Ok(())
}

pub async fn fednotif(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    fed_toggle_cmd(bot, msg, state, "notify_owner").await
}
pub async fn fedreason(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    fed_toggle_cmd(bot, msg, state, "require_reason").await
}

pub async fn fedstat(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let Some(fed_id) = repo::federations::chat_fed(&state.pool, msg.chat.id.0).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let (c, b, a) = repo::ferris_extra2::fed_counts(&state.pool, &fed_id).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        "fedstat_fmt",
        &[&fed_id, &c.to_string(), &b.to_string(), &a.to_string()],
    )
    .await?;
    Ok(())
}

pub async fn fedsubs(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let Some(fed_id) = repo::federations::chat_fed(&state.pool, msg.chat.id.0).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let subs = repo::ferris_extra2::fed_subs(&state.pool, &fed_id).await?;
    let text = if subs.is_empty() {
        "none".to_string()
    } else {
        subs.join(", ")
    };
    util::send_t(&bot, &state, &msg, "fedsubs_list", &[&util::esc(&text)]).await?;
    Ok(())
}

pub async fn subfed(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let Some(fed_id) = repo::federations::by_owner(&state.pool, uid).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let target = util::args_of(&msg);
    if repo::federations::get(&state.pool, &target)
        .await?
        .is_none()
    {
        util::send_t(&bot, &state, &msg, "fed_not_found", &[&target]).await?;
        return Ok(());
    }
    repo::ferris_extra2::fed_sub(&state.pool, &fed_id, &target).await?;
    util::send_t(&bot, &state, &msg, "subfed_ok", &[&target]).await?;
    Ok(())
}

pub async fn unsubfed(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let Some(fed_id) = repo::federations::by_owner(&state.pool, uid).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let target = util::args_of(&msg);
    let ok = repo::ferris_extra2::fed_unsub(&state.pool, &fed_id, &target).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if ok { "unsubfed_ok" } else { "unsubfed_none" },
        &[&target],
    )
    .await?;
    Ok(())
}

pub async fn myfeds(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let list = repo::ferris_extra2::fed_my(&state.pool, uid).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "myfeds_none", &[]).await?;
        return Ok(());
    }
    let text = list
        .iter()
        .map(|(f, n)| format!("<code>{f}</code> {}", util::esc(n)))
        .collect::<Vec<_>>()
        .join("\n");
    util::send_t(&bot, &state, &msg, "myfeds_list", &[&text]).await?;
    Ok(())
}

pub async fn quietfed(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    if repo::federations::chat_fed(&state.pool, msg.chat.id.0)
        .await?
        .is_none()
    {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    }
    let v = repo::ferris_extra2::fed_quiet_toggle(&state.pool, msg.chat.id.0).await?;
    toggle_reply(&bot, &state, &msg, "quietfed", v).await?;
    Ok(())
}

pub async fn renamefed(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let Some(fed_id) = repo::federations::by_owner(&state.pool, uid).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let name = util::args_of(&msg);
    if name.is_empty() {
        util::send_t(&bot, &state, &msg, "renamefed_usage", &[]).await?;
        return Ok(());
    }
    repo::ferris_extra2::fed_rename(&state.pool, &fed_id, &name).await?;
    util::send_t(&bot, &state, &msg, "renamefed_ok", &[&util::esc(&name)]).await?;
    Ok(())
}

pub async fn setfedlog(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let Some(fed_id) = repo::federations::by_owner(&state.pool, uid).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    match util::args_of(&msg).trim().parse::<i64>() {
        Ok(ch) => {
            repo::ferris_extra2::fed_set_log(&state.pool, &fed_id, Some(ch)).await?;
            util::send_t(&bot, &state, &msg, "fedlog_set", &[&ch.to_string()]).await?;
        }
        Err(_) => util::send_t(&bot, &state, &msg, "fedlog_usage", &[]).await?,
    }
    Ok(())
}

pub async fn unsetfedlog(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let Some(fed_id) = repo::federations::by_owner(&state.pool, uid).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    repo::ferris_extra2::fed_set_log(&state.pool, &fed_id, None).await?;
    util::send_t(&bot, &state, &msg, "fedlog_unset", &[]).await?;
    Ok(())
}

async fn toggler(
    bot: Bot,
    msg: Message,
    state: BotState,
    me: Me,
    table: &str,
    name: &str,
) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let v = repo::ferris_extra2::toggle_enabled(&state.pool, table, msg.chat.id.0).await?;
    toggle_reply(&bot, &state, &msg, name, v).await?;
    Ok(())
}

pub async fn digest(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    toggler(bot, msg, state, me, "digest_settings", "digest").await
}
pub async fn nightmode(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    toggler(bot, msg, state, me, "night_mode_settings", "nightmode").await
}
pub async fn probation(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    toggler(bot, msg, state, me, "probation_settings", "probation").await
}
pub async fn spamdb(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    toggler(bot, msg, state, me, "spam_db_settings", "spamdb").await
}
pub async fn aispam(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    toggler(bot, msg, state, me, "ai_spam_settings", "aispam").await
}
pub async fn spamfilter(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    toggler(bot, msg, state, me, "spam_filter_settings", "spamfilter").await
}
pub async fn spam(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if let Some(rep) = msg.reply_to_message() {
        let text = rep
            .text()
            .or_else(|| rep.caption())
            .unwrap_or("")
            .trim()
            .to_string();
        if !text.is_empty() {
            if !util::admin_guard(&bot, &state, &msg, &me, true).await {
                return Ok(());
            }
            let norm = crate::antispam::normalize(&text);
            let hash = crate::antispam::fnv1a_hex(&norm);
            let sender = rep.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
            let by = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
            repo::antispam_cfg::sample_add(
                &state.pool,
                msg.chat.id.0,
                "spam",
                &text,
                &norm,
                &hash,
                sender,
                by,
            )
            .await?;
            let _ = bot.delete_message(msg.chat.id, rep.id).await;
            util::send_t(&bot, &state, &msg, "spamsample_added", &[]).await?;
            return Ok(());
        }
    }
    toggler(bot, msg, state, me, "spam_filter_settings", "spamfilter").await
}

pub async fn spamsamples(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let n = repo::ferris_extra2::spam_samples_count(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "spamsamples_count", &[&n.to_string()]).await?;
    Ok(())
}

pub async fn forgetspam(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let n = repo::ferris_extra2::spam_samples_clear(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "forgetspam_ok", &[&n.to_string()]).await?;
    Ok(())
}

/// /recurring <seconds> <text> (or reply) — repeat a message on a schedule.
pub async fn recurring(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let low = args.trim().to_ascii_lowercase();
    if low.is_empty() || low == "list" {
        let rows = repo::tasks_cfg::recurring_list(&state.pool, msg.chat.id.0).await?;
        if rows.is_empty() {
            bot.send_message(msg.chat.id, "No recurring messages in this chat.")
                .await?;
        } else {
            let mut out = String::from("Recurring messages:\n");
            for (id, secs, text) in rows {
                out.push_str(&format!("#{id} every {secs}s — {text}\n"));
                if out.len() > 3500 {
                    out.push_str("…\n");
                    break;
                }
            }
            bot.send_message(msg.chat.id, out).await?;
        }
        return Ok(());
    }
    if let Some(rest_id) = low.strip_prefix("del") {
        let id: i64 = rest_id.trim().parse().unwrap_or(0);
        let ok =
            id > 0 && repo::tasks_cfg::recurring_delete(&state.pool, msg.chat.id.0, id).await?;
        let reply = if ok {
            format!("Deleted recurring #{id}.")
        } else {
            "Usage: /recurring del <id>".to_string()
        };
        bot.send_message(msg.chat.id, reply).await?;
        return Ok(());
    }
    let mut parts = args.splitn(2, char::is_whitespace);
    let secs: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let rest = parts.next().unwrap_or("").trim().to_string();
    let text = if rest.is_empty() {
        msg.reply_to_message()
            .and_then(|r| r.text().map(str::to_string))
            .unwrap_or_default()
    } else {
        rest
    };
    if secs < 60 || text.is_empty() {
        util::send_t(&bot, &state, &msg, "recurring_usage", &[]).await?;
        return Ok(());
    }
    let by = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    repo::tasks_cfg::recurring_add(&state.pool, msg.chat.id.0, &text, secs, by).await?;
    util::send_t(&bot, &state, &msg, "recurring_ok", &[&secs.to_string()]).await?;
    Ok(())
}

/// /reset — wipe moderation configuration for this chat.
pub async fn reset(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::tasks_cfg::reset_chat(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "reset_ok", &[]).await?;
    Ok(())
}

/// /anonadmin — toggle command handling for anonymous group admins.
pub async fn anonadmin(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let v = repo::tasks_cfg::anon_toggle(&state.pool, msg.chat.id.0).await?;
    toggle_reply(&bot, &state, &msg, "anonadmin", v).await?;
    Ok(())
}

/// /importfbans <source_fed> — copy federation bans into this chat's federation.
pub async fn importfbans(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let Some(dst) = repo::federations::chat_fed(&state.pool, msg.chat.id.0).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let src = util::args_of(&msg).trim().to_string();
    if src.is_empty() {
        util::send_t(&bot, &state, &msg, "importfbans_usage", &[]).await?;
        return Ok(());
    }
    if repo::federations::get(&state.pool, &src).await?.is_none() {
        util::send_t(&bot, &state, &msg, "fed_not_found", &[&util::esc(&src)]).await?;
        return Ok(());
    }
    let n = repo::tasks_cfg::import_fbans(&state.pool, &dst, &src).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        "importfbans_ok",
        &[&n.to_string(), &util::esc(&dst)],
    )
    .await?;
    Ok(())
}

/// Callback `setg:<key>`: toggle a chat setting from the /settings panel.
pub async fn on_settings_callback(bot: Bot, q: CallbackQuery, state: BotState) -> HandlerResult {
    crate::CALLBACKS_TOTAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some(data) = q.data.clone() else {
        return Ok(());
    };
    let Some(key) = data.strip_prefix("setg:") else {
        return Ok(());
    };
    let table = match key {
        "nightmode" => "night_mode_settings",
        "digest" => "digest_settings",
        "probation" => "probation_settings",
        "aispam" => "ai_spam_settings",
        "spamdb" => "spam_db_settings",
        "spamfilter" => "spam_filter_settings",
        "ephemeral" => "ephemeral_settings",
        _ => return Ok(()),
    };
    let Some(m) = q.message.clone() else {
        return Ok(());
    };
    let chat_id = m.chat().id.0;
    let uid = q.from.id.0 as i64;
    if !util::is_admin(&bot, &state, chat_id, uid).await {
        let _ = bot
            .answer_callback_query(q.id.clone())
            .text("admin only")
            .await;
        return Ok(());
    }
    let v = repo::ferris_extra2::toggle_enabled(&state.pool, table, chat_id).await?;
    let label = format!("{key}: {}", if v { "on" } else { "off" });
    let _ = bot.answer_callback_query(q.id.clone()).text(label).await;
    Ok(())
}
