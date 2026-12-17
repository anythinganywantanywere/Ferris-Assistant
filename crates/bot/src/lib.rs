//! ferris-rs bot crate: command definitions, dispatcher schema, handlers.
//!
//! Ferris Assistant command handlers, schema and dispatcher.
//! legacy bot (GPL-3.0, behavior observation only; no code copied).

use teloxide::dispatching::UpdateHandler;
use teloxide::prelude::*;
use teloxide::types::CallbackQuery;
use teloxide::utils::command::BotCommands;

pub mod antispam;
pub mod cmd_community;
pub mod cmd_content;
pub mod cmd_core;
pub mod cmd_extra;
pub mod cmd_extra2;
pub mod cmd_fed;
pub mod cmd_ferris;
pub mod cmd_misc;
pub mod cmd_mod;
pub mod cmd_protect;
pub mod cmd_settings;
pub mod help_catalog;
pub mod help_id;
pub mod i18n;
pub mod msglog;
pub mod setup;
pub mod state;
pub mod stats;
pub mod util;

pub use state::BotState;

pub type HandlerResult = Result<(), Box<dyn std::error::Error + Send + Sync>>;

/// Number of command updates received (exposed by /metrics).
pub static MESSAGES_TOTAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static CALLBACKS_TOTAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static FLOOD_TRIGGERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static GBAN_ENFORCEMENTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static ANTISPAM_HITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn cmd_last_seen()
-> &'static std::sync::Mutex<std::collections::HashMap<(i64, i64), std::time::Instant>> {
    static MAP: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<(i64, i64), std::time::Instant>>,
    > = std::sync::OnceLock::new();
    MAP.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn command_counts_map() -> &'static std::sync::Mutex<std::collections::HashMap<String, u64>> {
    static MAP: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, u64>>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// Count one handled command under its (lowercased) name.
pub fn inc_command(name: &str) {
    let mut m = command_counts_map()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *m.entry(name.to_string()).or_insert(0) += 1;
}

/// Per-command counters, sorted by name.
pub fn command_counts() -> Vec<(String, u64)> {
    let m = command_counts_map()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut v: Vec<(String, u64)> = m.iter().map(|(k, n)| (k.clone(), *n)).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// Command set for the implemented commands.
#[derive(BotCommands, Clone, Debug)]
#[command(rename_rule = "lowercase", description = "Supported commands:")]
pub enum Command {
    // core
    Start,
    Ping,
    Id,
    Help,
    #[command(aliases = ["setlang"])]
    Lang,
    // moderation
    Ban,
    Unban,
    Kick,
    Mute,
    Unmute,
    Warn,
    Warns,
    #[command(alias = "resetwarn")]
    ResetWarns,
    SetWarnLimit,
    SetWarnMode,
    Tban,
    Restrict,
    Unrestrict,
    Dban,
    Dkick,
    Tmute,
    BanList,
    BanInfo,
    Sban,
    Skick,
    Rmwarn,
    #[command(aliases = ["setlogchannel"])]
    SetLog,
    #[command(aliases = ["unsetlogchannel"])]
    UnsetLog,
    LogChannel,
    // content
    #[command(alias = "addnote")]
    Save,
    Get,
    #[command(alias = "saved")]
    Notes,
    #[command(alias = "rmnote")]
    Clear,
    #[command(alias = "addfilter")]
    Filter,
    Filters,
    #[command(aliases = ["rmfilter", "removefilter"])]
    Stop,
    SetRules,
    Rules,
    StopAll,
    #[command(alias = "clearrules")]
    ResetRules,
    SetWelcome,
    ResetWelcome,
    SetGoodbye,
    ResetGoodbye,
    Welcome,
    Goodbye,
    WelcomeBtn,
    // protection
    Lock,
    Unlock,
    Locks,
    LockTypes,
    #[command(aliases = ["blacklist", "addblocklist", "blocklist"])]
    AddBlacklist,
    #[command(aliases = ["rmblocklist", "unblacklist"])]
    RmBlacklist,
    #[command(alias = "blocklists")]
    Blacklists,
    SetFlood,
    Flood,
    Captcha,
    CaptchaMode,
    CaptchaTime,
    #[command(alias = "captchaattempts")]
    CaptchaMaxAttempts,
    CaptchaAction,
    Automod,
    // misc (M8 subset)
    Pin,
    Unpin,
    Pinned,
    UnpinAll,
    Purge,
    Del,
    Disable,
    Enable,
    Disabled,
    Report,
    Reports,
    AdminList,
    InviteLink,
    Setgtitle,
    Setgdesc,
    Promote,
    Demote,
    Title,
    Gban,
    Ungban,
    Gbanlist,
    Afk,
    Blsticker,
    Addblsticker,
    Rmblsticker,
    Blstickermode,
    Blacklistmode,
    Cleanservice,
    Cleanbluetext,
    Connect,
    Disconnect,
    Connection,
    Allowconnect,
    Delfed,
    Fedpromote,
    Feddemote,
    Fedchat,
    Fedrules,
    Me,
    Setme,
    Setbio,
    Bio,
    Info,
    Stats,
    Botstats,
    Chatinfo,
    Leavechat,
    Teamusers,
    Addsudo,
    Remsudo,
    Adddev,
    Remdev,
    Addreaction,
    Removereaction,
    Reactions,
    Resetreactions,
    Setfloodmode,
    Chatlist,
    Dwarn,
    Swarn,
    Warnings,
    ResetAllWarns,
    SetWarnTime,
    BanMe,
    KickMe,
    UnbanAll,
    Dmute,
    Smute,
    ClearAll,
    PrivNote,
    PurgeFrom,
    PurgeTo,
    BlAction,
    RemAllBl,
    Disableable,
    Disabledel,
    About,
    Donate,
    Extend,
    Commands,
    StickerId,
    RemoveBotKeyboard,
    MarkdownHelp,
    Delflood,
    CaptchaClear,
    Captchapending,
    Reconnect,
    Stat,
    Tell,
    Recurring,
    Reset,
    Github,
    Ud,
    Wiki,
    Tr,
    Zombies,
    Runs,
    Top,
    Rank,
    Poll,
    PurgeUser,
    Greet,
    Backup,
    Anonadmin,
    Importfbans,
    PrivateRules,
    RulesBtn,
    ResetRulesButton,
    AutoApprove,
    CleanWelcome,
    CleanGoodbye,
    Log,
    LogCategories,
    Nolog,
    Antichannelpin,
    Cleanlinked,
    Permapin,
    AdminCache,
    ClearAdminCache,
    Ephemeral,
    Timezone,
    Setgpic,
    Approval,
    Approve,
    Approved,
    Unapprove,
    UnapproveAll,
    Antiraid,
    AutoAntiraid,
    RaidTime,
    RaidActionTime,
    Chatfed,
    Fedadmins,
    Feddemoteme,
    Fednotif,
    Fedreason,
    Fedstat,
    Fedsubs,
    Subfed,
    Unsubfed,
    Myfeds,
    Quietfed,
    Renamefed,
    Setfedlog,
    Unsetfedlog,
    Digest,
    Nightmode,
    Probation,
    SpamDB,
    AISpam,
    SpamFilter,
    Spam,
    Spamsamples,
    Forgetspam,
    Permissions,
    Setpermissions,
    Settings,
    Export,
    Import,
    Broadcast,
    // federation
    NewFed,
    JoinFed,
    LeaveFed,
    FedInfo,
    FBan,
    UnFBan,
    FbanList,
}

/// Build the update handler schema.
pub fn schema() -> UpdateHandler<Box<dyn std::error::Error + Send + Sync>> {
    let command = Update::filter_message()
        .filter_command::<Command>()
        .filter_async(
            |cmd: Command, msg: Message, state: BotState, bot: Bot| async move {
                let name = format!("{cmd:?}").to_lowercase();
                // light per-user command cooldown (800ms) in groups, owner exempt
                if msg.chat.id.0 < 0
                    && let Some(u) = msg.from.as_ref().map(|u| u.id.0 as i64)
                    && state.cfg.owner_id != Some(u)
                {
                    let now = std::time::Instant::now();
                    let mut map = cmd_last_seen().lock().unwrap_or_else(|e| e.into_inner());
                    let key = (msg.chat.id.0, u);
                    if let Some(prev) = map.get(&key)
                        && now.duration_since(*prev) < std::time::Duration::from_millis(800)
                    {
                        return false;
                    }
                    if map.len() > 5000 {
                        map.clear();
                    }
                    map.insert(key, now);
                }
                if msg.chat.id.0 < 0
                    && msg.from.as_ref().is_some_and(|u| u.id.0 == 1087968824)
                    && !ferris_db::repo::tasks_cfg::anon_get(&state.pool, msg.chat.id.0)
                        .await
                        .unwrap_or(false)
                {
                    return false;
                }
                inc_command(&name);
                crate::stats::command(msg.chat.id.0, &name);
                if msg.chat.id.0 < 0 {
                    let uid = msg.from.as_ref().map(|u| u.id.0 as i64).unwrap_or(0);
                    if let Ok(Some(ch)) =
                        ferris_db::repo::logchannels::get(&state.pool, msg.chat.id.0).await
                        && ferris_db::repo::ferris_extra2::log_category_on(
                            &state.pool,
                            msg.chat.id.0,
                            "admin",
                        )
                        .await
                        .unwrap_or(true)
                    {
                        let line = format!("[audit] /{name} by {uid}");
                        let _ = bot.send_message(teloxide::types::ChatId(ch), line).await;
                    }
                }
                if msg.chat.is_private() {
                    return true;
                }
                !ferris_db::repo::disable::is_disabled(&state.pool, msg.chat.id.0, &name)
                    .await
                    .unwrap_or(false)
            },
        )
        // core
        .branch(dptree::case![Command::Start].endpoint(cmd_core::start))
        .branch(dptree::case![Command::Ping].endpoint(cmd_core::ping))
        .branch(dptree::case![Command::Id].endpoint(cmd_core::id))
        .branch(dptree::case![Command::Help].endpoint(cmd_core::help))
        .branch(dptree::case![Command::Lang].endpoint(cmd_core::lang))
        // moderation
        .branch(dptree::case![Command::Ban].endpoint(cmd_mod::ban))
        .branch(dptree::case![Command::Unban].endpoint(cmd_mod::unban))
        .branch(dptree::case![Command::Kick].endpoint(cmd_mod::kick))
        .branch(dptree::case![Command::Mute].endpoint(cmd_mod::mute))
        .branch(dptree::case![Command::Unmute].endpoint(cmd_mod::unmute))
        .branch(dptree::case![Command::Warn].endpoint(cmd_mod::warn))
        .branch(dptree::case![Command::Warns].endpoint(cmd_mod::warns))
        .branch(dptree::case![Command::ResetWarns].endpoint(cmd_mod::resetwarns))
        .branch(dptree::case![Command::SetWarnLimit].endpoint(cmd_mod::setwarnlimit))
        .branch(dptree::case![Command::SetWarnMode].endpoint(cmd_mod::setwarnmode))
        .branch(dptree::case![Command::SetLog].endpoint(cmd_mod::setlog))
        .branch(dptree::case![Command::UnsetLog].endpoint(cmd_mod::unsetlog))
        .branch(dptree::case![Command::LogChannel].endpoint(cmd_mod::logchannel))
        .branch(dptree::case![Command::Tban].endpoint(cmd_mod::tban))
        .branch(dptree::case![Command::Restrict].endpoint(cmd_mod::restrict))
        .branch(dptree::case![Command::Unrestrict].endpoint(cmd_mod::unrestrict))
        .branch(dptree::case![Command::Dban].endpoint(cmd_mod::dban))
        .branch(dptree::case![Command::Dkick].endpoint(cmd_mod::dkick))
        .branch(dptree::case![Command::BanList].endpoint(cmd_mod::banlist))
        .branch(dptree::case![Command::BanInfo].endpoint(cmd_mod::baninfo))
        .branch(dptree::case![Command::Sban].endpoint(cmd_mod::sban))
        .branch(dptree::case![Command::Skick].endpoint(cmd_mod::skick))
        .branch(dptree::case![Command::Rmwarn].endpoint(cmd_mod::rmwarn))
        // content
        .branch(dptree::case![Command::Save].endpoint(cmd_content::save))
        .branch(dptree::case![Command::Get].endpoint(cmd_content::get))
        .branch(dptree::case![Command::Notes].endpoint(cmd_content::notes))
        .branch(dptree::case![Command::Clear].endpoint(cmd_content::clear))
        .branch(dptree::case![Command::Filter].endpoint(cmd_content::filter))
        .branch(dptree::case![Command::Filters].endpoint(cmd_content::filters))
        .branch(dptree::case![Command::Stop].endpoint(cmd_content::stop))
        .branch(dptree::case![Command::SetRules].endpoint(cmd_content::setrules))
        .branch(dptree::case![Command::Rules].endpoint(cmd_content::rules))
        .branch(dptree::case![Command::ResetRules].endpoint(cmd_content::resetrules))
        .branch(dptree::case![Command::SetWelcome].endpoint(cmd_content::setwelcome))
        .branch(dptree::case![Command::ResetWelcome].endpoint(cmd_content::resetwelcome))
        .branch(dptree::case![Command::SetGoodbye].endpoint(cmd_content::setgoodbye))
        .branch(dptree::case![Command::ResetGoodbye].endpoint(cmd_content::resetgoodbye))
        .branch(dptree::case![Command::Welcome].endpoint(cmd_content::welcome))
        .branch(dptree::case![Command::Goodbye].endpoint(cmd_content::goodbye))
        .branch(dptree::case![Command::WelcomeBtn].endpoint(cmd_content::welcomebtn))
        // protection
        .branch(dptree::case![Command::Lock].endpoint(cmd_protect::lock))
        .branch(dptree::case![Command::Unlock].endpoint(cmd_protect::unlock))
        .branch(dptree::case![Command::Locks].endpoint(cmd_protect::locks))
        .branch(dptree::case![Command::LockTypes].endpoint(cmd_protect::locktypes))
        .branch(dptree::case![Command::AddBlacklist].endpoint(cmd_protect::addblacklist))
        .branch(dptree::case![Command::RmBlacklist].endpoint(cmd_protect::rmblacklist))
        .branch(dptree::case![Command::Blacklists].endpoint(cmd_protect::blacklists))
        .branch(dptree::case![Command::SetFlood].endpoint(cmd_protect::setflood))
        .branch(dptree::case![Command::Flood].endpoint(cmd_protect::flood))
        .branch(dptree::case![Command::Captcha].endpoint(cmd_protect::captcha))
        .branch(dptree::case![Command::CaptchaMode].endpoint(cmd_misc::captchamode))
        .branch(dptree::case![Command::CaptchaTime].endpoint(cmd_misc::captchatime))
        .branch(dptree::case![Command::CaptchaMaxAttempts].endpoint(cmd_misc::captchamaxattempts))
        .branch(dptree::case![Command::CaptchaAction].endpoint(cmd_misc::captchaaction))
        .branch(dptree::case![Command::Automod].endpoint(cmd_extra2::automod))
        // misc
        .branch(dptree::case![Command::Pin].endpoint(cmd_misc::pin))
        .branch(dptree::case![Command::Unpin].endpoint(cmd_misc::unpin))
        .branch(dptree::case![Command::Pinned].endpoint(cmd_misc::pinned))
        .branch(dptree::case![Command::UnpinAll].endpoint(cmd_misc::unpinall))
        .branch(dptree::case![Command::Purge].endpoint(cmd_misc::purge))
        .branch(dptree::case![Command::Del].endpoint(cmd_misc::del))
        .branch(dptree::case![Command::Disable].endpoint(cmd_misc::disable))
        .branch(dptree::case![Command::Enable].endpoint(cmd_misc::enable))
        .branch(dptree::case![Command::Disabled].endpoint(cmd_misc::disabled))
        .branch(dptree::case![Command::Report].endpoint(cmd_misc::report))
        .branch(dptree::case![Command::Reports].endpoint(cmd_misc::reports))
        .branch(dptree::case![Command::AdminList].endpoint(cmd_misc::adminlist))
        .branch(dptree::case![Command::InviteLink].endpoint(cmd_misc::invitelink))
        .branch(dptree::case![Command::Setgtitle].endpoint(cmd_misc::setgtitle))
        .branch(dptree::case![Command::Setgdesc].endpoint(cmd_misc::setgdesc))
        .branch(dptree::case![Command::Promote].endpoint(cmd_ferris::promote))
        .branch(dptree::case![Command::Demote].endpoint(cmd_ferris::demote))
        .branch(dptree::case![Command::Title].endpoint(cmd_ferris::title))
        .branch(dptree::case![Command::Tmute].endpoint(cmd_ferris::tmute))
        .branch(dptree::case![Command::StopAll].endpoint(cmd_ferris::stopall))
        .branch(dptree::case![Command::Gban].endpoint(cmd_ferris::gban))
        .branch(dptree::case![Command::Ungban].endpoint(cmd_ferris::ungban))
        .branch(dptree::case![Command::Gbanlist].endpoint(cmd_ferris::gbanlist))
        .branch(dptree::case![Command::Afk].endpoint(cmd_ferris::afk))
        .branch(dptree::case![Command::Blsticker].endpoint(cmd_ferris::blsticker))
        .branch(dptree::case![Command::Addblsticker].endpoint(cmd_ferris::addblsticker))
        .branch(dptree::case![Command::Rmblsticker].endpoint(cmd_ferris::rmblsticker))
        .branch(dptree::case![Command::Blstickermode].endpoint(cmd_ferris::blstickermode))
        .branch(dptree::case![Command::Blacklistmode].endpoint(cmd_ferris::blacklistmode))
        .branch(dptree::case![Command::Cleanservice].endpoint(cmd_ferris::cleanservice))
        .branch(dptree::case![Command::Cleanbluetext].endpoint(cmd_ferris::cleanbluetext))
        .branch(dptree::case![Command::Connect].endpoint(cmd_ferris::connect))
        .branch(dptree::case![Command::Disconnect].endpoint(cmd_ferris::disconnect))
        .branch(dptree::case![Command::Connection].endpoint(cmd_ferris::connection))
        .branch(dptree::case![Command::Allowconnect].endpoint(cmd_ferris::allowconnect))
        .branch(dptree::case![Command::Delfed].endpoint(cmd_ferris::delfed))
        .branch(dptree::case![Command::Fedpromote].endpoint(cmd_ferris::fedpromote))
        .branch(dptree::case![Command::Feddemote].endpoint(cmd_ferris::feddemote))
        .branch(dptree::case![Command::Fedchat].endpoint(cmd_ferris::fedchat))
        .branch(dptree::case![Command::Fedrules].endpoint(cmd_ferris::fedrules))
        .branch(dptree::case![Command::Me].endpoint(cmd_ferris::me))
        .branch(dptree::case![Command::Setme].endpoint(cmd_ferris::setme))
        .branch(dptree::case![Command::Setbio].endpoint(cmd_ferris::setbio))
        .branch(dptree::case![Command::Bio].endpoint(cmd_ferris::bio))
        .branch(dptree::case![Command::Info].endpoint(cmd_ferris::info))
        .branch(dptree::case![Command::Stats].endpoint(cmd_ferris::stats))
        .branch(dptree::case![Command::Botstats].endpoint(cmd_ferris::botstats))
        .branch(dptree::case![Command::Chatinfo].endpoint(cmd_ferris::chatinfo))
        .branch(dptree::case![Command::Leavechat].endpoint(cmd_ferris::leavechat))
        .branch(dptree::case![Command::Teamusers].endpoint(cmd_ferris::teamusers))
        .branch(dptree::case![Command::Addsudo].endpoint(cmd_ferris::addsudo))
        .branch(dptree::case![Command::Remsudo].endpoint(cmd_ferris::remsudo))
        .branch(dptree::case![Command::Adddev].endpoint(cmd_ferris::adddev))
        .branch(dptree::case![Command::Remdev].endpoint(cmd_ferris::remdev))
        .branch(dptree::case![Command::Addreaction].endpoint(cmd_ferris::addreaction))
        .branch(dptree::case![Command::Removereaction].endpoint(cmd_ferris::removereaction))
        .branch(dptree::case![Command::Reactions].endpoint(cmd_ferris::reactions))
        .branch(dptree::case![Command::Resetreactions].endpoint(cmd_ferris::resetreactions))
        .branch(dptree::case![Command::Setfloodmode].endpoint(cmd_ferris::setfloodmode))
        .branch(dptree::case![Command::Chatlist].endpoint(cmd_ferris::chatlist))
        .branch(dptree::case![Command::Permissions].endpoint(cmd_ferris::permissions))
        .branch(dptree::case![Command::Setpermissions].endpoint(cmd_ferris::setpermissions))
        .branch(dptree::case![Command::Settings].endpoint(cmd_ferris::settings))
        .branch(dptree::case![Command::Export].endpoint(cmd_ferris::export))
        .branch(dptree::case![Command::Import].endpoint(cmd_ferris::import))
        .branch(dptree::case![Command::Broadcast].endpoint(cmd_ferris::broadcast))
        .branch(dptree::case![Command::Dwarn].endpoint(cmd_extra::dwarn))
        .branch(dptree::case![Command::Swarn].endpoint(cmd_extra::swarn))
        .branch(dptree::case![Command::Warnings].endpoint(cmd_extra::warnings))
        .branch(dptree::case![Command::ResetAllWarns].endpoint(cmd_extra::resetallwarns))
        .branch(dptree::case![Command::SetWarnTime].endpoint(cmd_extra::setwarntime))
        .branch(dptree::case![Command::BanMe].endpoint(cmd_extra::banme))
        .branch(dptree::case![Command::KickMe].endpoint(cmd_extra::kickme))
        .branch(dptree::case![Command::UnbanAll].endpoint(cmd_extra::unbanall))
        .branch(dptree::case![Command::Dmute].endpoint(cmd_extra::dmute))
        .branch(dptree::case![Command::Smute].endpoint(cmd_extra::smute))
        .branch(dptree::case![Command::ClearAll].endpoint(cmd_extra::clearall))
        .branch(dptree::case![Command::PrivNote].endpoint(cmd_extra::privnote))
        .branch(dptree::case![Command::PurgeFrom].endpoint(cmd_extra::purgefrom))
        .branch(dptree::case![Command::PurgeTo].endpoint(cmd_extra::purgeto))
        .branch(dptree::case![Command::BlAction].endpoint(cmd_extra::blaction))
        .branch(dptree::case![Command::RemAllBl].endpoint(cmd_extra::remallbl))
        .branch(dptree::case![Command::Disableable].endpoint(cmd_extra::disableable))
        .branch(dptree::case![Command::Disabledel].endpoint(cmd_extra::disabledel))
        .branch(dptree::case![Command::About].endpoint(cmd_extra::about))
        .branch(dptree::case![Command::Donate].endpoint(cmd_extra::donate))
        .branch(dptree::case![Command::Extend].endpoint(cmd_extra::extend))
        .branch(dptree::case![Command::Commands].endpoint(cmd_extra::commands))
        .branch(dptree::case![Command::StickerId].endpoint(cmd_extra::stickerid))
        .branch(dptree::case![Command::RemoveBotKeyboard].endpoint(cmd_extra::removebotkeyboard))
        .branch(dptree::case![Command::MarkdownHelp].endpoint(cmd_extra::markdownhelp))
        .branch(dptree::case![Command::Delflood].endpoint(cmd_extra::delflood))
        .branch(dptree::case![Command::CaptchaClear].endpoint(cmd_extra::captchaclear))
        .branch(dptree::case![Command::Captchapending].endpoint(cmd_extra::captchapending))
        .branch(dptree::case![Command::Reconnect].endpoint(cmd_extra::reconnect))
        .branch(dptree::case![Command::Stat].endpoint(cmd_extra::stat))
        .branch(dptree::case![Command::Tell].endpoint(cmd_extra::tell))
        .branch(dptree::case![Command::Recurring].endpoint(cmd_extra2::recurring))
        .branch(dptree::case![Command::Reset].endpoint(cmd_extra2::reset))
        .branch(dptree::case![Command::Github].endpoint(cmd_extra::github))
        .branch(dptree::case![Command::Ud].endpoint(cmd_extra::ud))
        .branch(dptree::case![Command::Wiki].endpoint(cmd_extra::wiki))
        .branch(dptree::case![Command::Tr].endpoint(cmd_extra::tr))
        .branch(dptree::case![Command::Zombies].endpoint(cmd_extra::zombies))
        .branch(dptree::case![Command::Runs].endpoint(cmd_extra::runs))
        .branch(dptree::case![Command::Top].endpoint(cmd_community::top))
        .branch(dptree::case![Command::Rank].endpoint(cmd_community::rank))
        .branch(dptree::case![Command::Poll].endpoint(cmd_community::poll))
        .branch(dptree::case![Command::PurgeUser].endpoint(cmd_community::purgeuser))
        .branch(dptree::case![Command::Greet].endpoint(cmd_community::greet))
        .branch(dptree::case![Command::Backup].endpoint(cmd_community::backup))
        .branch(dptree::case![Command::Anonadmin].endpoint(cmd_extra2::anonadmin))
        .branch(dptree::case![Command::Importfbans].endpoint(cmd_extra2::importfbans))
        .branch(dptree::case![Command::PrivateRules].endpoint(cmd_extra2::privaterules))
        .branch(dptree::case![Command::RulesBtn].endpoint(cmd_extra2::rulesbtn))
        .branch(dptree::case![Command::ResetRulesButton].endpoint(cmd_extra2::resetrulesbutton))
        .branch(dptree::case![Command::AutoApprove].endpoint(cmd_extra2::autoapprove))
        .branch(dptree::case![Command::CleanWelcome].endpoint(cmd_extra2::cleanwelcome))
        .branch(dptree::case![Command::CleanGoodbye].endpoint(cmd_extra2::cleangoodbye))
        .branch(dptree::case![Command::Log].endpoint(cmd_extra2::log_cmd))
        .branch(dptree::case![Command::LogCategories].endpoint(cmd_extra2::logcategories))
        .branch(dptree::case![Command::Nolog].endpoint(cmd_extra2::nolog))
        .branch(dptree::case![Command::Antichannelpin].endpoint(cmd_extra2::antichannelpin))
        .branch(dptree::case![Command::Cleanlinked].endpoint(cmd_extra2::cleanlinked))
        .branch(dptree::case![Command::Permapin].endpoint(cmd_extra2::permapin))
        .branch(dptree::case![Command::AdminCache].endpoint(cmd_extra2::admincache))
        .branch(dptree::case![Command::ClearAdminCache].endpoint(cmd_extra2::clearadmincache))
        .branch(dptree::case![Command::Ephemeral].endpoint(cmd_extra2::ephemeral))
        .branch(dptree::case![Command::Timezone].endpoint(cmd_extra2::timezone))
        .branch(dptree::case![Command::Setgpic].endpoint(cmd_extra2::setgpic))
        .branch(dptree::case![Command::Approval].endpoint(cmd_extra2::approval))
        .branch(dptree::case![Command::Approve].endpoint(cmd_extra2::approve))
        .branch(dptree::case![Command::Approved].endpoint(cmd_extra2::approved))
        .branch(dptree::case![Command::Unapprove].endpoint(cmd_extra2::unapprove))
        .branch(dptree::case![Command::UnapproveAll].endpoint(cmd_extra2::unapproveall))
        .branch(dptree::case![Command::Antiraid].endpoint(cmd_extra2::antiraid))
        .branch(dptree::case![Command::AutoAntiraid].endpoint(cmd_extra2::autoantiraid))
        .branch(dptree::case![Command::RaidTime].endpoint(cmd_extra2::raidtime))
        .branch(dptree::case![Command::RaidActionTime].endpoint(cmd_extra2::raidactiontime))
        .branch(dptree::case![Command::Chatfed].endpoint(cmd_extra2::chatfed))
        .branch(dptree::case![Command::Fedadmins].endpoint(cmd_extra2::fedadmins))
        .branch(dptree::case![Command::Feddemoteme].endpoint(cmd_extra2::feddemoteme))
        .branch(dptree::case![Command::Fednotif].endpoint(cmd_extra2::fednotif))
        .branch(dptree::case![Command::Fedreason].endpoint(cmd_extra2::fedreason))
        .branch(dptree::case![Command::Fedstat].endpoint(cmd_extra2::fedstat))
        .branch(dptree::case![Command::Fedsubs].endpoint(cmd_extra2::fedsubs))
        .branch(dptree::case![Command::Subfed].endpoint(cmd_extra2::subfed))
        .branch(dptree::case![Command::Unsubfed].endpoint(cmd_extra2::unsubfed))
        .branch(dptree::case![Command::Myfeds].endpoint(cmd_extra2::myfeds))
        .branch(dptree::case![Command::Quietfed].endpoint(cmd_extra2::quietfed))
        .branch(dptree::case![Command::Renamefed].endpoint(cmd_extra2::renamefed))
        .branch(dptree::case![Command::Setfedlog].endpoint(cmd_extra2::setfedlog))
        .branch(dptree::case![Command::Unsetfedlog].endpoint(cmd_extra2::unsetfedlog))
        .branch(dptree::case![Command::Digest].endpoint(cmd_extra2::digest))
        .branch(dptree::case![Command::Nightmode].endpoint(cmd_extra2::nightmode))
        .branch(dptree::case![Command::Probation].endpoint(cmd_extra2::probation))
        .branch(dptree::case![Command::SpamDB].endpoint(cmd_extra2::spamdb))
        .branch(dptree::case![Command::AISpam].endpoint(cmd_extra2::aispam))
        .branch(dptree::case![Command::SpamFilter].endpoint(cmd_extra2::spamfilter))
        .branch(dptree::case![Command::Spam].endpoint(cmd_extra2::spam))
        .branch(dptree::case![Command::Spamsamples].endpoint(cmd_extra2::spamsamples))
        .branch(dptree::case![Command::Forgetspam].endpoint(cmd_extra2::forgetspam))
        // federation
        .branch(dptree::case![Command::NewFed].endpoint(cmd_fed::newfed))
        .branch(dptree::case![Command::JoinFed].endpoint(cmd_fed::joinfed))
        .branch(dptree::case![Command::LeaveFed].endpoint(cmd_fed::leavefed))
        .branch(dptree::case![Command::FedInfo].endpoint(cmd_fed::fedinfo))
        .branch(dptree::case![Command::FBan].endpoint(cmd_fed::fban))
        .branch(dptree::case![Command::UnFBan].endpoint(cmd_fed::unfban))
        .branch(dptree::case![Command::FbanList].endpoint(cmd_fed::fbanlist));

    let join_req = Update::filter_chat_join_request().endpoint(cmd_protect::on_join_request);

    let join = Update::filter_message()
        .filter(|msg: Message| msg.new_chat_members().is_some_and(|v| !v.is_empty()))
        .endpoint(cmd_protect::on_join_captcha);

    let leave = Update::filter_message()
        .filter(|msg: Message| msg.left_chat_member().is_some())
        .endpoint(cmd_content::on_leave);

    let pin_change = Update::filter_message()
        .filter(|msg: Message| msg.pinned_message().is_some())
        .endpoint(cmd_misc::on_pin_change);

    let sticker = Update::filter_message()
        .filter(|msg: Message| msg.sticker().is_some())
        .endpoint(cmd_protect::on_sticker);

    let text = Update::filter_message()
        .filter(|msg: Message| msg.text().is_some_and(|t| !t.starts_with('/')))
        .endpoint(cmd_protect::on_text);

    let callback = Update::filter_callback_query()
        .filter(|q: CallbackQuery| {
            q.data
                .as_deref()
                .is_some_and(|d| d.starts_with("captcha:") || d.starts_with("captchare:"))
        })
        .endpoint(cmd_protect::on_captcha_callback);

    let inline = Update::filter_inline_query().endpoint(cmd_core::on_inline_query);

    let run_cb = Update::filter_callback_query()
        .filter(|q: CallbackQuery| q.data.as_deref().is_some_and(|d| d.starts_with("run:")))
        .endpoint(cmd_core::on_run_callback);

    let settings_cb = Update::filter_callback_query()
        .filter(|q: CallbackQuery| q.data.as_deref().is_some_and(|d| d.starts_with("setg:")))
        .endpoint(cmd_extra2::on_settings_callback);

    let logcat_cb = Update::filter_callback_query()
        .filter(|q: CallbackQuery| q.data.as_deref().is_some_and(|d| d.starts_with("logcat:")))
        .endpoint(cmd_extra2::on_logcat_callback);

    let ham_cb = Update::filter_callback_query()
        .filter(|q: CallbackQuery| q.data.as_deref().is_some_and(|d| d.starts_with("ham:")))
        .endpoint(cmd_protect::on_ham_callback);

    let report_cb = Update::filter_callback_query()
        .filter(|q: CallbackQuery| q.data.as_deref().is_some_and(|d| d.starts_with("rep:")))
        .endpoint(cmd_misc::on_report_callback);

    let help_cb = Update::filter_callback_query()
        .filter(|q: CallbackQuery| {
            q.data
                .as_deref()
                .is_some_and(|d| d.starts_with("help:") || d.starts_with("cmd:"))
        })
        .endpoint(cmd_core::on_help_callback);

    dptree::entry()
        .branch(command)
        .branch(join_req)
        .branch(join)
        .branch(leave)
        .branch(pin_change)
        .branch(sticker)
        .branch(text)
        .branch(callback)
        .branch(help_cb)
        .branch(settings_cb)
        .branch(logcat_cb)
        .branch(ham_cb)
        .branch(report_cb)
        .branch(inline)
        .branch(run_cb)
}

/// Sweep periodic in-memory watcher maps (called from the scheduler tick).
pub fn cleanup_caches() {
    crate::antispam::cleanup_maps();
    crate::cmd_protect::cleanup_maps();
    crate::stats::cleanup();
    crate::msglog::cleanup();
    if let Ok(mut m) = cmd_last_seen().lock() {
        m.retain(|_, t| t.elapsed() < std::time::Duration::from_secs(60));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_core_and_alias_commands() {
        let bot = "ferrisassistant_bot";
        assert!(matches!(Command::parse("/start", bot), Ok(Command::Start)));
        assert!(matches!(
            Command::parse("/resetwarn", bot),
            Ok(Command::ResetWarns)
        ));
        assert!(matches!(Command::parse("/saved", bot), Ok(Command::Notes)));
        assert!(matches!(
            Command::parse("/rmfilter", bot),
            Ok(Command::Stop)
        ));
        assert!(matches!(
            Command::parse("/blacklist", bot),
            Ok(Command::AddBlacklist)
        ));
        assert!(matches!(
            Command::parse("/automod", bot),
            Ok(Command::Automod)
        ));
        assert!(matches!(
            Command::parse("/welcomebtn", bot),
            Ok(Command::WelcomeBtn)
        ));
    }

    #[test]
    fn rejects_unknown_command() {
        assert!(Command::parse("/nope", "ferrisassistant_bot").is_err());
    }

    #[test]
    fn clearrules_alias_points_to_resetrules() {
        assert!(matches!(
            Command::parse("/clearrules", "ferrisassistant_bot"),
            Ok(Command::ResetRules)
        ));
    }

    #[test]
    fn named_placeholders_are_replaced() {
        let s = i18n::tfn("en", "gban_enforced", &[("a0", "Bob"), ("a1", "spam")]);
        assert!(s.contains("Bob") && s.contains("spam"));
    }

    #[test]
    fn new_feature_strings_render_in_both_locales() {
        for lang in ["en", "id"] {
            let alert = i18n::tf(lang, "spam_alert_body", &["1", "Bob", "hi"]);
            assert!(alert.contains("tg://user?id=1"), "{alert}");
            assert!(alert.contains("Bob"));
            assert!(!alert.contains("{$"), "{alert}");
            let days = i18n::tf(lang, "automod_days", &["7"]);
            assert!(days.contains('7') && !days.contains("{$"), "{days}");
            let fed = i18n::tf(lang, "fedban_join", &["Bob", "spam"]);
            assert!(fed.contains("Bob") && !fed.contains("{$"), "{fed}");
        }
    }

    #[test]
    fn search_returns_matching_commands() {
        let hits = help_catalog::search("ban");
        assert!(hits.iter().any(|c| c.name == "ban"));
        assert!(help_catalog::search("zzzz-not-a-command").is_empty());
    }

    #[test]
    fn captcha_attempts_alias_resolves() {
        assert!(matches!(
            Command::parse("/captchaattempts", "ferrisassistant_bot"),
            Ok(Command::CaptchaMaxAttempts)
        ));
    }

    #[test]
    fn every_command_has_indonesian_help() {
        for c in help_catalog::CATALOG {
            assert!(
                help_id::get(c.name).is_some(),
                "{} is missing an Indonesian description",
                c.name
            );
        }
        let ban = help_catalog::find("ban").unwrap();
        assert_eq!(help_catalog::desc("en", ban), ban.desc);
        assert_ne!(help_catalog::desc("id", ban), ban.desc);
        assert!(
            help_catalog::search_lang("id", "mengeluarkan")
                .iter()
                .any(|c| c.name == "ban")
        );
    }

    #[test]
    fn help_catalog_has_unique_commands() {
        let mut names: Vec<&str> = help_catalog::CATALOG.iter().map(|c| c.name).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(total, names.len());
        assert_eq!(total, 229);
        for c in help_catalog::CATALOG {
            assert!(!c.desc.is_empty(), "{} needs a description", c.name);
            assert!(!c.usage.is_empty(), "{} needs a usage", c.name);
            assert!(!c.example.is_empty(), "{} needs an example", c.name);
        }
    }
}
