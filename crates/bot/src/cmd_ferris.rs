//! Features ported from Ferris-Assistant (MIT, Arumi) that ferris-rs lacked:
//! admin promote/demote/title, tmute, stopall, gbans, afk, blstickers,
//! blacklistmode, cleaners, connections, federation extras, reactions,
//! user bio/info, team/dev management, stats.

use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::{ChatPermissions, Me, UserId};

use crate::HandlerResult;
use crate::state::BotState;
use crate::util;

async fn target(state: &BotState, msg: &Message, args: &str) -> Option<(i64, String)> {
    util::resolve_target(state, msg, args).await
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

// ---------- admin ----------

pub async fn promote(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let Some((uid, name)) = target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    bot.promote_chat_member(msg.chat.id, UserId(uid as u64))
        .can_manage_chat(true)
        .can_delete_messages(true)
        .can_restrict_members(true)
        .can_invite_users(true)
        .can_pin_messages(true)
        .can_manage_video_chats(true)
        .send()
        .await?;
    util::send_t(&bot, &state, &msg, "promote_ok", &[&name]).await?;
    Ok(())
}

pub async fn demote(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let Some((uid, name)) = target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    bot.promote_chat_member(msg.chat.id, UserId(uid as u64))
        .send()
        .await?;
    util::send_t(&bot, &state, &msg, "demote_ok", &[&name]).await?;
    Ok(())
}

pub async fn title(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let Some(rep) = msg.reply_to_message() else {
        util::send_t(&bot, &state, &msg, "title_chat_usage", &[]).await?;
        return Ok(());
    };
    let Some(u) = &rep.from else {
        util::send_t(&bot, &state, &msg, "title_chat_usage", &[]).await?;
        return Ok(());
    };
    let t = util::args_of(&msg);
    if t.is_empty() {
        util::send_t(&bot, &state, &msg, "title_chat_usage", &[]).await?;
        return Ok(());
    }
    bot.set_chat_administrator_custom_title(msg.chat.id, u.id, t)
        .await?;
    util::send_t(&bot, &state, &msg, "title_ok", &[]).await?;
    Ok(())
}

// ---------- mutes ----------

pub async fn tmute(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, true).await {
        return Ok(());
    }
    let Some((uid, name, rest)) = resolve_full(&state, &msg).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let (dur_tok, _) = match rest.split_once(char::is_whitespace) {
        Some((d, r)) => (d, r.trim().to_string()),
        None => (rest.as_str(), String::new()),
    };
    let Some(secs) = util::parse_duration(dur_tok) else {
        util::send_t(&bot, &state, &msg, "duration_usage", &[]).await?;
        return Ok(());
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let Some(until) = chrono::DateTime::from_timestamp(now + secs, 0) else {
        util::send_t(&bot, &state, &msg, "duration_usage", &[]).await?;
        return Ok(());
    };
    bot.restrict_chat_member(msg.chat.id, UserId(uid as u64), ChatPermissions::empty())
        .until_date(until)
        .send()
        .await?;
    util::send_t(&bot, &state, &msg, "tmute_ok", &[&name, dur_tok]).await?;
    Ok(())
}

// ---------- filters ----------

pub async fn stopall(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let n = repo::filters::clear_all(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "stopall_ok", &[&n.to_string()]).await?;
    Ok(())
}

// ---------- gbans ----------

pub async fn gban(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid_caller = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if !(util::is_owner(&state, uid_caller).await || util::is_dev(&state, uid_caller).await) {
        util::send_t(&bot, &state, &msg, "sudo_only", &[]).await?;
        return Ok(());
    }
    let args = util::args_of(&msg);
    let Some((uid, name)) = target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let reason = args
        .split_once(char::is_whitespace)
        .map(|(_, r)| r.trim().to_string())
        .unwrap_or_default();
    repo::ferris::gban_add(&state.pool, uid, &reason, uid_caller).await?;
    util::send_t(&bot, &state, &msg, "gban_ok", &[&name]).await?;
    Ok(())
}

pub async fn ungban(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid_caller = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if !(util::is_owner(&state, uid_caller).await || util::is_dev(&state, uid_caller).await) {
        util::send_t(&bot, &state, &msg, "sudo_only", &[]).await?;
        return Ok(());
    }
    let args = util::args_of(&msg);
    let Some((uid, name)) = target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let ok = repo::ferris::gban_remove(&state.pool, uid).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if ok { "ungban_ok" } else { "ungban_none" },
        &[&name],
    )
    .await?;
    Ok(())
}

pub async fn gbanlist(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::ferris::gban_list(&state.pool).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "gban_empty", &[]).await?;
        return Ok(());
    }
    let mut text = crate::i18n::t(&util::lang_for(&state, &msg).await, "gban_header");
    for (uid, reason, _) in list.iter().take(50) {
        text.push_str(&format!("\n• <code>{uid}</code> {}", util::esc(reason)));
    }
    bot.send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

// ---------- afk ----------

pub async fn afk(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    util::touch(&state, &msg).await;
    let reason = util::args_of(&msg);
    let reason = if reason.is_empty() {
        "AFK".to_string()
    } else {
        reason
    };
    repo::ferris::afk_set(&state.pool, uid, msg.chat.id.0, &reason).await?;
    util::send_t(&bot, &state, &msg, "afk_set", &[&util::esc(&reason)]).await?;
    Ok(())
}

// ---------- sticker blacklist ----------

pub async fn blsticker(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::ferris::sticker_list(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "blsticker_empty", &[]).await?;
    } else {
        util::send_t(&bot, &state, &msg, "blsticker_list", &[&list.join(", ")]).await?;
    }
    Ok(())
}

pub async fn addblsticker(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let sticker = msg
        .reply_to_message()
        .and_then(|r| r.sticker())
        .map(|s| s.file.id.0.clone())
        .or_else(|| {
            let a = util::args_of(&msg);
            if a.is_empty() { None } else { Some(a) }
        });
    let Some(id) = sticker else {
        util::send_t(&bot, &state, &msg, "blsticker_usage", &[]).await?;
        return Ok(());
    };
    repo::ferris::sticker_add(&state.pool, msg.chat.id.0, &id).await?;
    util::send_t(&bot, &state, &msg, "blsticker_added", &[]).await?;
    Ok(())
}

pub async fn rmblsticker(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let id = util::args_of(&msg);
    let ok = repo::ferris::sticker_remove(&state.pool, msg.chat.id.0, &id).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if ok {
            "blsticker_removed"
        } else {
            "blsticker_missing"
        },
        &[],
    )
    .await?;
    Ok(())
}

pub async fn blstickermode(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let action = util::args_of(&msg).to_lowercase();
    if !["delete", "mute", "ban", "kick"].contains(&action.as_str()) {
        util::send_t(&bot, &state, &msg, "blsticker_mode_usage", &[]).await?;
        return Ok(());
    }
    repo::ferris::sticker_set_action(&state.pool, msg.chat.id.0, &action).await?;
    util::send_t(&bot, &state, &msg, "blsticker_mode_set", &[&action]).await?;
    Ok(())
}

// ---------- blacklist default mode ----------

pub async fn blacklistmode(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let action = util::args_of(&msg).to_lowercase();
    if !["delete", "mute", "ban", "kick"].contains(&action.as_str()) {
        util::send_t(&bot, &state, &msg, "blacklistmode_usage", &[]).await?;
        return Ok(());
    }
    repo::ferris::bl_set_action(&state.pool, msg.chat.id.0, &action).await?;
    util::send_t(&bot, &state, &msg, "blacklistmode_set", &[&action]).await?;
    Ok(())
}

// ---------- cleaners ----------

async fn cleaner_toggle(
    bot: &Bot,
    state: &BotState,
    msg: &Message,
    me: &Me,
    which: &str,
    on: bool,
) -> HandlerResult {
    if !util::admin_guard(bot, state, msg, me, false).await {
        return Ok(());
    }
    let (mut svc, mut blue) = repo::ferris::cleaner_get(&state.pool, msg.chat.id.0).await?;
    if which == "service" {
        svc = on;
    } else {
        blue = on;
    }
    repo::ferris::cleaner_set(&state.pool, msg.chat.id.0, svc, blue).await?;
    util::send_t(
        bot,
        state,
        msg,
        "cleaner_toggled",
        &[which, if on { "on" } else { "off" }],
    )
    .await?;
    Ok(())
}

pub async fn cleanservice(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    let on = !matches!(
        util::args_of(&msg).to_lowercase().as_str(),
        "off" | "no" | "false" | "disable"
    );
    cleaner_toggle(&bot, &state, &msg, &me, "service", on).await
}

pub async fn cleanbluetext(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    let on = !matches!(
        util::args_of(&msg).to_lowercase().as_str(),
        "off" | "no" | "false" | "disable"
    );
    cleaner_toggle(&bot, &state, &msg, &me, "bluetext", on).await
}

// ---------- connections ----------

pub async fn connect(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    if !msg.chat.is_private() {
        util::send_t(&bot, &state, &msg, "pm_only", &[]).await?;
        return Ok(());
    }
    let arg = util::args_of(&msg);
    let Ok(chat_id) = arg.trim().parse::<i64>() else {
        util::send_t(&bot, &state, &msg, "connect_usage", &[]).await?;
        return Ok(());
    };
    if !repo::ferris::conn_allowed(&state.pool, chat_id).await? {
        util::send_t(&bot, &state, &msg, "connect_not_allowed", &[]).await?;
        return Ok(());
    }
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    repo::ferris::conn_set(&state.pool, uid, chat_id).await?;
    util::send_t(&bot, &state, &msg, "connect_ok", &[&chat_id.to_string()]).await?;
    Ok(())
}

pub async fn disconnect(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    if !msg.chat.is_private() {
        util::send_t(&bot, &state, &msg, "pm_only", &[]).await?;
        return Ok(());
    }
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let n = repo::ferris::conn_clear(&state.pool, uid).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if n > 0 {
            "disconnect_ok"
        } else {
            "disconnect_none"
        },
        &[],
    )
    .await?;
    Ok(())
}

pub async fn connection(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    match repo::ferris::conn_get(&state.pool, uid).await? {
        Some(cid) => {
            util::send_t(
                &bot,
                &state,
                &msg,
                "connection_current",
                &[&cid.to_string()],
            )
            .await?
        }
        None => util::send_t(&bot, &state, &msg, "connection_none", &[]).await?,
    }
    Ok(())
}

pub async fn allowconnect(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let on = !matches!(
        util::args_of(&msg).to_lowercase().as_str(),
        "off" | "no" | "false" | "disable"
    );
    repo::ferris::conn_allow(&state.pool, msg.chat.id.0, on).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        "allowconnect_set",
        &[if on { "on" } else { "off" }],
    )
    .await?;
    Ok(())
}

// ---------- federation extras ----------

pub async fn delfed(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    match repo::federations::by_owner(&state.pool, uid).await? {
        Some(fed_id) => {
            repo::ferris::fed_del(&state.pool, &fed_id).await?;
            util::send_t(&bot, &state, &msg, "delfed_ok", &[&fed_id]).await?;
        }
        None => util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?,
    }
    Ok(())
}

pub async fn fedpromote(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let Some(fed_id) = repo::federations::by_owner(&state.pool, uid).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let args = util::args_of(&msg);
    let Some((tid, name)) = target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let _ = repo::users::upsert(&state.pool, tid, None, Some(&name)).await;
    repo::fed_extra::add_admin(&state.pool, &fed_id, tid).await?;
    util::send_t(&bot, &state, &msg, "fedpromote_ok", &[&name]).await?;
    Ok(())
}

pub async fn feddemote(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let Some(fed_id) = repo::federations::by_owner(&state.pool, uid).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let args = util::args_of(&msg);
    let Some((tid, name)) = target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let ok = repo::fed_extra::remove_admin(&state.pool, &fed_id, tid).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if ok { "feddemote_ok" } else { "feddemote_none" },
        &[&name],
    )
    .await?;
    Ok(())
}

pub async fn fedchat(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let Some(fed_id) = repo::federations::chat_fed(&state.pool, msg.chat.id.0).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let chats = repo::federations::chats(&state.pool, &fed_id).await?;
    let ids = chats
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    util::send_t(&bot, &state, &msg, "fedchat_list", &[&fed_id, &ids]).await?;
    Ok(())
}

pub async fn fedrules(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let Some(fed_id) = repo::federations::chat_fed(&state.pool, msg.chat.id.0).await? else {
        util::send_t(&bot, &state, &msg, "fed_none_here", &[]).await?;
        return Ok(());
    };
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    let is_owner = repo::fed_extra::owner(&state.pool, &fed_id).await? == Some(uid);
    let args = util::args_of(&msg);
    if is_owner && !args.is_empty() {
        repo::ferris::fed_set_rules(&state.pool, &fed_id, &args).await?;
        util::send_t(&bot, &state, &msg, "fedrules_set", &[]).await?;
    } else {
        match repo::ferris::fed_rules(&state.pool, &fed_id).await? {
            Some(r) if !r.trim().is_empty() => {
                bot.send_message(msg.chat.id, r).await?;
            }
            _ => util::send_t(&bot, &state, &msg, "fedrules_none", &[]).await?,
        }
    }
    Ok(())
}

// ---------- reactions ----------

pub async fn addreaction(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let mut parts = args.split_whitespace();
    let (Some(keyword), Some(emoji)) = (parts.next(), parts.next()) else {
        util::send_t(&bot, &state, &msg, "addreaction_usage", &[]).await?;
        return Ok(());
    };
    repo::ferris::reaction_add(&state.pool, msg.chat.id.0, &keyword.to_lowercase(), emoji).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        "reaction_added",
        &[&keyword.to_lowercase(), emoji],
    )
    .await?;
    Ok(())
}

pub async fn removereaction(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let kw = util::args_of(&msg).to_lowercase();
    let ok = repo::ferris::reaction_remove(&state.pool, msg.chat.id.0, &kw).await?;
    util::send_t(
        &bot,
        &state,
        &msg,
        if ok {
            "reaction_removed"
        } else {
            "reaction_missing"
        },
        &[],
    )
    .await?;
    Ok(())
}

pub async fn reactions(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::ferris::reaction_list(&state.pool, msg.chat.id.0).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "reactions_empty", &[]).await?;
        return Ok(());
    }
    let text = list
        .iter()
        .map(|(k, e)| format!("{} → {}", util::esc(k), util::esc(e)))
        .collect::<Vec<_>>()
        .join("\n");
    util::send_t(&bot, &state, &msg, "reactions_list", &[&text]).await?;
    Ok(())
}

pub async fn resetreactions(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    repo::ferris::reaction_clear(&state.pool, msg.chat.id.0).await?;
    util::send_t(&bot, &state, &msg, "reactions_cleared", &[]).await?;
    Ok(())
}

// ---------- user tools ----------

async fn set_bio(bot: &Bot, state: &BotState, msg: &Message, text: String) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    repo::users::upsert(&state.pool, uid, None, None).await?;
    repo::ferris::bio_set(&state.pool, uid, &text).await?;
    util::send_t(bot, state, msg, "bio_set", &[]).await?;
    Ok(())
}

pub async fn setme(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let args = util::args_of(&msg);
    let text = if !args.is_empty() {
        args
    } else if let Some(rep) = msg.reply_to_message() {
        rep.text().unwrap_or("").to_string()
    } else {
        String::new()
    };
    if text.is_empty() {
        util::send_t(&bot, &state, &msg, "bio_usage", &[]).await?;
        return Ok(());
    }
    set_bio(&bot, &state, &msg, text).await
}

pub async fn me(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    match repo::ferris::bio_get(&state.pool, uid).await? {
        Some(b) if !b.trim().is_empty() => {
            util::send_t(&bot, &state, &msg, "bio_show", &[&util::esc(&b)]).await?
        }
        _ => util::send_t(&bot, &state, &msg, "bio_none", &[]).await?,
    }
    Ok(())
}

pub async fn setbio(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    setme(bot, msg, state).await
}

pub async fn bio(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    me(bot, msg, state).await
}

pub async fn info(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let args = util::args_of(&msg);
    let uid = if let Some((id, _)) = target(&state, &msg, &args).await {
        id
    } else {
        msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0)
    };
    let user = repo::users::get(&state.pool, uid).await?;
    let warns = repo::warns::get_user(&state.pool, msg.chat.id.0, uid).await?;
    let banned = repo::bans::list(&state.pool, msg.chat.id.0)
        .await?
        .iter()
        .any(|(u, _)| *u == uid);
    let uname = user
        .as_ref()
        .and_then(|u| u.username.clone())
        .map(|u| format!("@{u}"))
        .unwrap_or_else(|| "-".to_string());
    let name = user
        .as_ref()
        .and_then(|u| u.name.clone())
        .unwrap_or_default();
    let wc = warns
        .as_ref()
        .and_then(|w| w.num_warns)
        .unwrap_or(0)
        .to_string();
    let text = format!(
        "id: <code>{uid}</code>\nusername: {}\nname: {}\nwarns: {wc}\nbanned: {}",
        util::esc(&uname),
        util::esc(&name),
        if banned { "yes" } else { "no" }
    );
    bot.send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

async fn stats_text(state: &BotState, msg: &Message) -> Result<String, ferris_db::DbError> {
    let users = repo::ferris::user_count(&state.pool).await?;
    let chats = repo::ferris::chat_count(&state.pool).await?;
    let today = repo::ferris::chat_stats_today(&state.pool, msg.chat.id.0)
        .await
        .unwrap_or((0, 0, 0));
    let total = repo::ferris::chat_messages_total(&state.pool, msg.chat.id.0)
        .await
        .unwrap_or(0);
    Ok(format!(
        "users: {users}\nchats: {chats}\nmessages today: {}\njoins/leaves today: {}/{}\nmessages total: {}",
        today.0, today.1, today.2, total
    ))
}

pub async fn stats(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let text = stats_text(&state, &msg).await?;
    bot.send_message(msg.chat.id, format!("<b>Statistics</b>\n{text}"))
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

pub async fn botstats(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    stats(bot, msg, state).await
}

pub async fn chatinfo(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let cid = msg.chat.id.0;
    let chat = repo::chats::get(&state.pool, cid).await?;
    let name = chat
        .as_ref()
        .and_then(|c| c.chat_name.clone())
        .or_else(|| msg.chat.title().map(|t| t.to_string()))
        .unwrap_or_default();
    let lang = chat
        .as_ref()
        .and_then(|c| c.language.clone())
        .unwrap_or_else(|| "en".to_string());
    let warns = repo::warns::settings(&state.pool, cid)
        .await?
        .and_then(|s| s.warn_limit)
        .unwrap_or(3);
    let text = format!(
        "id: <code>{cid}</code>\nname: {}\nlanguage: {}\nwarn_limit: {warns}",
        util::esc(&name),
        util::esc(&lang)
    );
    bot.send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

pub async fn leavechat(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if !(util::is_owner(&state, uid).await || util::is_dev(&state, uid).await) {
        util::send_t(&bot, &state, &msg, "sudo_only", &[]).await?;
        return Ok(());
    }
    bot.leave_chat(msg.chat.id).await?;
    Ok(())
}

pub async fn teamusers(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let list = repo::ferris::dev_list(&state.pool).await?;
    if list.is_empty() {
        util::send_t(&bot, &state, &msg, "team_empty", &[]).await?;
        return Ok(());
    }
    let mut text = crate::i18n::t(&util::lang_for(&state, &msg).await, "team_header");
    for (uid, dev, sudo) in list {
        let role = match (dev, sudo) {
            (true, true) => "dev+sudo",
            (true, false) => "dev",
            (false, true) => "sudo",
            _ => "-",
        };
        text.push_str(&format!("\n• <code>{uid}</code> {role}"));
    }
    bot.send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

async fn team_set(
    bot: &Bot,
    state: &BotState,
    msg: &Message,
    dev: bool,
    sudo: bool,
) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if !util::is_owner(state, uid).await {
        util::send_t(bot, state, msg, "owner_only", &[]).await?;
        return Ok(());
    }
    let args = util::args_of(msg);
    let Some((tid, name)) = target(state, msg, &args).await else {
        util::send_t(bot, state, msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let _ = repo::users::upsert(&state.pool, tid, None, Some(&name)).await;
    let cur = repo::devs::get(&state.pool, tid).await?;
    let (mut d, mut s) = (
        cur.as_ref().and_then(|d| d.is_dev).unwrap_or(false),
        cur.as_ref().and_then(|d| d.sudo).unwrap_or(false),
    );
    // caller passes desired flags for one role; keep the other role
    match (dev, sudo) {
        (true, true) => {
            d = true;
            s = true;
        }
        (true, false) => d = true,
        (false, true) => s = true,
        (false, false) => {
            d = false;
            s = false;
        }
    }
    if !d && !s {
        repo::devs::remove(&state.pool, tid).await?;
    } else {
        repo::ferris::dev_set(&state.pool, tid, d, s).await?;
    }
    util::send_t(bot, state, msg, "team_set", &[&name]).await?;
    Ok(())
}

pub async fn addsudo(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    team_set(&bot, &state, &msg, false, true).await
}

pub async fn remsudo(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    if !util::is_owner(
        &state,
        msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0),
    )
    .await
    {
        util::send_t(&bot, &state, &msg, "owner_only", &[]).await?;
        return Ok(());
    }
    let args = util::args_of(&msg);
    let Some((tid, name)) = target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let cur = repo::devs::get(&state.pool, tid).await?;
    let dev = cur.as_ref().and_then(|d| d.is_dev).unwrap_or(false);
    if dev {
        repo::ferris::dev_set(&state.pool, tid, true, false).await?;
    } else {
        repo::devs::remove(&state.pool, tid).await?;
    }
    util::send_t(&bot, &state, &msg, "team_set", &[&name]).await?;
    Ok(())
}

pub async fn adddev(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    team_set(&bot, &state, &msg, true, false).await
}

pub async fn remdev(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    if !util::is_owner(
        &state,
        msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0),
    )
    .await
    {
        util::send_t(&bot, &state, &msg, "owner_only", &[]).await?;
        return Ok(());
    }
    let args = util::args_of(&msg);
    let Some((tid, name)) = target(&state, &msg, &args).await else {
        util::send_t(&bot, &state, &msg, "reply_or_id", &[]).await?;
        return Ok(());
    };
    let cur = repo::devs::get(&state.pool, tid).await?;
    let sudo = cur.as_ref().and_then(|d| d.sudo).unwrap_or(false);
    if sudo {
        repo::ferris::dev_set(&state.pool, tid, false, true).await?;
    } else {
        repo::devs::remove(&state.pool, tid).await?;
    }
    util::send_t(&bot, &state, &msg, "team_set", &[&name]).await?;
    Ok(())
}

// ---------- remaining Ferris-Assistant commands ----------

pub async fn setfloodmode(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let args = util::args_of(&msg);
    let mut parts = args.split_whitespace();
    let action = parts.next().unwrap_or("").to_lowercase();
    if !["delete", "mute", "ban", "kick"].contains(&action.as_str()) {
        util::send_t(&bot, &state, &msg, "setfloodmode_usage", &[]).await?;
        return Ok(());
    }
    let time = parts
        .next()
        .and_then(|t| t.parse::<i32>().ok())
        .filter(|t| (1..=86_400).contains(t))
        .unwrap_or(60);
    repo::antiflood::set_action(&state.pool, msg.chat.id.0, &action, time).await?;
    util::send_t(&bot, &state, &msg, "setfloodmode_set", &[&action]).await?;
    Ok(())
}

pub async fn chatlist(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if !(util::is_owner(&state, uid).await || util::is_dev(&state, uid).await) {
        util::send_t(&bot, &state, &msg, "sudo_only", &[]).await?;
        return Ok(());
    }
    let list = repo::chats::all(&state.pool).await?;
    let mut text = format!("chats: {}\n", list.len());
    for (cid, name) in list.iter().take(50) {
        text.push_str(&format!(
            "\n• <code>{cid}</code> {}",
            util::esc(name.as_deref().unwrap_or(""))
        ));
    }
    bot.send_message(msg.chat.id, text)
        .parse_mode(teloxide::types::ParseMode::Html)
        .await?;
    Ok(())
}

fn describe_perms(p: &ChatPermissions) -> String {
    let flags = [
        ("send_messages", p.can_send_messages()),
        ("send_polls", p.can_send_polls()),
        ("send_other", p.can_send_other_messages()),
        ("send_photos", p.can_send_photos()),
        ("send_videos", p.can_send_videos()),
        ("send_audios", p.can_send_audios()),
        ("send_documents", p.can_send_documents()),
        ("invite_users", p.can_invite_users()),
        ("pin_messages", p.can_pin_messages()),
        ("change_info", p.can_change_info()),
    ];
    flags
        .iter()
        .filter(|(_, v)| *v)
        .map(|(k, _)| *k)
        .collect::<Vec<_>>()
        .join(", ")
}

pub async fn permissions(bot: Bot, msg: Message) -> HandlerResult {
    let info = bot.get_chat(msg.chat.id).await?;
    match info.permissions() {
        Some(p) => {
            let desc = describe_perms(&p);
            let text = format!(
                "Default permissions: {}",
                if desc.is_empty() {
                    "none".to_string()
                } else {
                    util::esc(&desc)
                }
            );
            bot.send_message(msg.chat.id, text).await?;
        }
        None => {
            bot.send_message(msg.chat.id, "Default permissions: unknown (not a group?)")
                .await?;
        }
    }
    Ok(())
}

pub async fn setpermissions(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let arg = util::args_of(&msg).to_lowercase();
    let perms = match arg.as_str() {
        "all" | "open" => ChatPermissions::all(),
        "restricted" | "none" | "locked" => ChatPermissions::empty(),
        "text" => ChatPermissions::SEND_MESSAGES | ChatPermissions::SEND_POLLS,
        "media" => {
            ChatPermissions::SEND_MESSAGES
                | ChatPermissions::SEND_PHOTOS
                | ChatPermissions::SEND_VIDEOS
                | ChatPermissions::SEND_AUDIOS
                | ChatPermissions::SEND_DOCUMENTS
                | ChatPermissions::SEND_OTHER_MESSAGES
        }
        _ => {
            util::send_t(&bot, &state, &msg, "setpermissions_usage", &[]).await?;
            return Ok(());
        }
    };
    bot.set_chat_permissions(msg.chat.id, perms).await?;
    util::send_t(&bot, &state, &msg, "setpermissions_ok", &[&arg]).await?;
    Ok(())
}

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
    state: &BotState,
    cid: i64,
) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
    let notes = repo::notes::list(&state.pool, cid)
        .await?
        .into_iter()
        .map(|n| serde_json::json!({"name": n.note_name, "content": n.note_content}))
        .collect::<Vec<_>>();
    let filters = repo::filters::list(&state.pool, cid)
        .await?
        .into_iter()
        .map(|f| serde_json::json!({"keyword": f.keyword, "reply": f.filter_reply}))
        .collect::<Vec<_>>();
    let rules = repo::rules::get(&state.pool, cid)
        .await?
        .and_then(|r| r.rules);
    let locks = repo::locks::list_locked(&state.pool, cid)
        .await?
        .into_iter()
        .map(|l| l.lock_type)
        .collect::<Vec<_>>();
    let blacklist = repo::blacklists::list(&state.pool, cid)
        .await?
        .into_iter()
        .map(|b| serde_json::json!({"word": b.word, "action": b.action, "reason": b.reason}))
        .collect::<Vec<_>>();
    let disable = repo::disable::list(&state.pool, cid)
        .await?
        .into_iter()
        .map(|d| d.command)
        .collect::<Vec<_>>();
    let warn = repo::warns::settings(&state.pool, cid).await?;

    let g = repo::greetings::get(&state.pool, cid).await?;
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

    let automod = repo::automod::get(&state.pool, cid).await?;
    let automod_json = match automod {
        Some(a) => serde_json::json!({
            "enabled": a.enabled,
            "block_links": a.block_links,
            "block_forwards": a.block_forwards,
            "new_members_only": a.new_members_only,
            "new_member_days": a.new_member_days,
            "allowlist": a.domain_allowlist,
            "exempt": repo::automod::exempt_list(&state.pool, cid).await?,
        }),
        None => serde_json::json!({"enabled": false}),
    };

    let captcha = repo::captcha::enabled(&state.pool, cid)
        .await
        .unwrap_or(false);
    let captcha_json = serde_json::json!({
        "enabled": captcha,
        "mode": repo::captcha_cfg::get_mode(&state.pool, cid).await?,
        "timeout": repo::captcha_cfg::get_timeout(&state.pool, cid).await?,
        "max_attempts": repo::captcha_cfg::get_max_attempts(&state.pool, cid).await?,
        "failure_action": repo::captcha_cfg::get_failure_action(&state.pool, cid).await?,
        "join_requests": repo::captcha_cfg::get_join_requests(&state.pool, cid).await?,
    });

    let flood = repo::antiflood::get(&state.pool, cid).await?;
    let antiflood_json = match flood {
        Some(f) => serde_json::json!({
            "limit": f.flood_limit,
            "action": f.action,
            "action_time": f.flood_action_time,
        }),
        None => serde_json::json!({"limit": 0}),
    };

    let logcats = repo::ferris_extra2::log_row(&state.pool, cid).await?;
    let log_json = serde_json::json!({
        "channel": repo::logchannels::get(&state.pool, cid).await?,
        "categories": logcats.map(|(_, s, a, u, au, r, o, w)| serde_json::json!({
            "settings": s, "admin": a, "user": u, "automated": au,
            "reports": r, "other": o, "warns": w,
        })),
    });

    let (mode, threshold, db_on, db_action, cas, lols, shared, ai) =
        repo::antispam_cfg::cfg(&state.pool, cid).await?;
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

    let night = repo::night_mode::get(&state.pool, cid).await?;
    let night_json = match night {
        Some((enabled, start, end, locks)) => serde_json::json!({
            "enabled": enabled, "start": start, "end": end, "locks": locks,
        }),
        None => serde_json::json!({"enabled": false}),
    };
    let (digest_on, digest_dest) = repo::ferris_extra2::digest_get(&state.pool, cid).await?;
    let (probation_on, probation_secs) =
        repo::ferris_extra2::probation_get(&state.pool, cid).await?;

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
        "timezone": repo::ferris_extra2::timezone_get(&state.pool, cid).await?,
        "nightmode": night_json,
        "digest": {"enabled": digest_on, "destination": digest_dest},
        "probation": {"enabled": probation_on, "duration": probation_secs},
        "ephemeral": repo::features_extra::ephemeral_enabled(&state.pool, cid).await?,
    }))
}

pub async fn export(bot: Bot, msg: Message, state: BotState, me: Me) -> HandlerResult {
    if !util::admin_guard(&bot, &state, &msg, &me, false).await {
        return Ok(());
    }
    let backup = build_backup(&state, msg.chat.id.0).await?;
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
    state: &BotState,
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
                repo::notes::save(&state.pool, cid, &name.to_lowercase(), content).await?;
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
                repo::filters::save(&state.pool, cid, &kw.to_lowercase(), rep).await?;
                count += 1;
            }
        }
    }
    if let Some(rules) = v.get("rules").and_then(|x| x.as_str())
        && !rules.trim().is_empty()
    {
        repo::rules::set(&state.pool, cid, rules).await?;
        count += 1;
    }
    if let Some(arr) = v.get("locks").and_then(|x| x.as_array()) {
        for l in arr {
            if let Some(t) = l.as_str()
                && crate::cmd_protect::LOCK_TYPES.contains(&t)
            {
                repo::locks::set(&state.pool, cid, t, true).await?;
                count += 1;
            }
        }
    }
    if let Some(arr) = v.get("blacklist").and_then(|x| x.as_array()) {
        for b in arr {
            if let Some(word) = b.get("word").and_then(|x| x.as_str()) {
                repo::blacklists::add(
                    &state.pool,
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
        repo::greetings::set_welcome(&state.pool, cid, w).await?;
        count += 1;
    }
    if let Some(g) = v.get("goodbye").and_then(|x| x.as_str())
        && !g.is_empty()
    {
        repo::greetings::set_goodbye(&state.pool, cid, g).await?;
        count += 1;
    }
    if let Some(limit) = v.get("warn_limit").and_then(|x| x.as_i64()) {
        repo::warns::set_limit(&state.pool, cid, limit).await?;
        count += 1;
    }
    if let Some(mode) = v.get("warn_mode").and_then(|x| x.as_str()) {
        repo::warns::set_mode(&state.pool, cid, mode).await?;
        count += 1;
    }
    if let Some(arr) = v.get("disabled").and_then(|x| x.as_array()) {
        for d in arr {
            if let Some(cmd) = d.as_str() {
                repo::disable::set(&state.pool, cid, cmd, true).await?;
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
                repo::greetings::set_welcome(&state.pool, cid, text).await?;
            } else {
                repo::greetings::set_goodbye(&state.pool, cid, text).await?;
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
            repo::greetings::set_media(&state.pool, cid, kind, file_id, name).await?;
            count += 1;
        }
        if let Some(btns) = g.get("buttons").filter(|b| b.is_array()) {
            repo::greetings::set_buttons(&state.pool, cid, kind, btns).await?;
            count += 1;
        }
    }

    if let Some(a) = v.get("automod").filter(|a| a.is_object()) {
        if let Some(on) = a.get("enabled").and_then(|x| x.as_bool()) {
            repo::automod::set(&state.pool, cid, "enabled", on).await?;
            count += 1;
        }
        for field in ["block_links", "block_forwards", "new_members_only"] {
            if let Some(on) = a.get(field).and_then(|x| x.as_bool()) {
                repo::automod::set(&state.pool, cid, field, on).await?;
                count += 1;
            }
        }
        if let Some(days) = a.get("new_member_days").and_then(|x| x.as_i64()) {
            repo::automod::set_days(&state.pool, cid, days as i32).await?;
            count += 1;
        }
        if let Some(arr) = a.get("allowlist").and_then(|x| x.as_array()) {
            for d in arr.iter().filter_map(|x| x.as_str()) {
                repo::automod::allow_add(&state.pool, cid, d).await?;
                count += 1;
            }
        }
        if let Some(arr) = a.get("exempt").and_then(|x| x.as_array()) {
            for uid in arr.iter().filter_map(|x| x.as_i64()) {
                repo::automod::exempt_add(&state.pool, cid, uid, 0).await?;
                count += 1;
            }
        }
    }

    if let Some(c) = v.get("captcha").filter(|c| c.is_object()) {
        if let Some(on) = c.get("enabled").and_then(|x| x.as_bool()) {
            repo::captcha::set_enabled(&state.pool, cid, on).await?;
            count += 1;
        }
        if let Some(mode) = c.get("mode").and_then(|x| x.as_str())
            && ["math", "text", "image"].contains(&mode)
        {
            repo::captcha_cfg::set_mode(&state.pool, cid, mode).await?;
            count += 1;
        }
        if let Some(t) = c.get("timeout").and_then(|x| x.as_i64())
            && (1..=600).contains(&t)
        {
            repo::captcha_cfg::set_timeout(&state.pool, cid, t as i32).await?;
            count += 1;
        }
        if let Some(n) = c.get("max_attempts").and_then(|x| x.as_i64())
            && (1..=3).contains(&n)
        {
            repo::captcha_cfg::set_max_attempts(&state.pool, cid, n as i32).await?;
            count += 1;
        }
        if let Some(a) = c.get("failure_action").and_then(|x| x.as_str())
            && ["kick", "ban", "mute"].contains(&a)
        {
            repo::captcha_cfg::set_action(&state.pool, cid, a).await?;
            count += 1;
        }
        if let Some(on) = c.get("join_requests").and_then(|x| x.as_bool()) {
            repo::captcha_cfg::set_join_requests(&state.pool, cid, on).await?;
            count += 1;
        }
    }

    if let Some(f) = v.get("antiflood").filter(|f| f.is_object()) {
        if let Some(limit) = f.get("limit").and_then(|x| x.as_i64())
            && limit >= 0
        {
            repo::antiflood::set_limit(&state.pool, cid, limit).await?;
            count += 1;
        }
        if let Some(action) = f.get("action").and_then(|x| x.as_str())
            && ["mute", "ban", "kick", "warn", "tban", "tmute"].contains(&action)
        {
            let time = f.get("action_time").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
            repo::antiflood::set_action(&state.pool, cid, action, time).await?;
            count += 1;
        }
    }

    if let Some(l) = v.get("log").filter(|l| l.is_object()) {
        if let Some(ch) = l.get("channel").and_then(|x| x.as_i64()) {
            repo::logchannels::set(&state.pool, cid, ch).await?;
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
            ] {
                if let Some(on) = cats.get(cat).and_then(|x| x.as_bool()) {
                    repo::ferris_extra2::log_category_set(&state.pool, cid, cat, on).await?;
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
            repo::antispam_cfg::set_filter(&state.pool, cid, mode, threshold).await?;
            count += 1;
        }
        if let Some(db_on) = s.get("db_enabled").and_then(|x| x.as_bool()) {
            repo::antispam_cfg::spamdb_set(
                &state.pool,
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
            repo::antispam_cfg::ai_set(&state.pool, cid, ai).await?;
            count += 1;
        }
    }

    if let Some(tz) = v.get("timezone").and_then(|x| x.as_str())
        && !tz.is_empty()
    {
        repo::ferris_extra2::timezone_set(&state.pool, cid, tz).await?;
        count += 1;
    }

    if let Some(n) = v.get("nightmode").filter(|n| n.is_object()) {
        let start = n.get("start").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let end = n.get("end").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
        let locks = n.get("locks").and_then(|x| x.as_str()).unwrap_or("");
        if (0..=1439).contains(&start) && (0..=1439).contains(&end) && !locks.is_empty() {
            repo::night_mode::set(&state.pool, cid, start, end, locks).await?;
            count += 1;
        }
        if let Some(on) = n.get("enabled").and_then(|x| x.as_bool()) {
            repo::night_mode::set_enabled(&state.pool, cid, on).await?;
            count += 1;
        }
    }

    if let Some(d) = v.get("digest").filter(|d| d.is_object()) {
        let dest = d.get("destination").and_then(|x| x.as_str());
        let dest = dest.filter(|x| ["", "group", "log"].contains(x));
        repo::ferris_extra2::digest_set(
            &state.pool,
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
                &state.pool,
                cid,
                p.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                secs as i32,
            )
            .await?;
            count += 1;
        }
    }

    if let Some(on) = v.get("ephemeral").and_then(|x| x.as_bool()) {
        repo::ferris_extra2::ephemeral_set(&state.pool, cid, on).await?;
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
    let count = apply_backup(&state, cid, &v).await?;
    util::send_t(&bot, &state, &msg, "import_ok", &[&count.to_string()]).await?;
    Ok(())
}

pub async fn broadcast(bot: Bot, msg: Message, state: BotState) -> HandlerResult {
    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
    if !util::is_owner(&state, uid).await {
        util::send_t(&bot, &state, &msg, "owner_only", &[]).await?;
        return Ok(());
    }
    let text = util::args_of(&msg);
    let text = if text.is_empty() {
        msg.reply_to_message()
            .and_then(|r| r.text().map(|s| s.to_string()))
            .unwrap_or_default()
    } else {
        text
    };
    if text.is_empty() {
        util::send_t(&bot, &state, &msg, "broadcast_usage", &[]).await?;
        return Ok(());
    }
    let chats = repo::chats::all(&state.pool).await?;
    let mut sent = 0usize;
    for (cid, _) in chats {
        if bot
            .send_message(teloxide::types::ChatId(cid), &text)
            .await
            .is_ok()
        {
            sent += 1;
        }
    }
    util::send_t(&bot, &state, &msg, "broadcast_done", &[&sent.to_string()]).await?;
    Ok(())
}
