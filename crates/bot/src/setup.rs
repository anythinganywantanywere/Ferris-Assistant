//! One-time Bot API setup: command menu and bot profile text.
//!
//! Telegram only shows 100 commands per scope, so the menu exposes the first
//! hundred catalogue entries (core, moderation, content, protection, admin)
//! with localized descriptions. The full list stays available via `/help`.

use teloxide::prelude::*;
use teloxide::types::BotCommand;

use crate::help_catalog;

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    text.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
}

fn menu(lang: &str) -> Vec<BotCommand> {
    help_catalog::CATALOG
        .iter()
        .take(100)
        .map(|c| BotCommand::new(c.name, clip(help_catalog::desc(lang, c), 250)))
        .collect()
}

/// Register the command menu (default + Indonesian) and the profile text.
pub async fn register(bot: &Bot) {
    if let Err(err) = bot.set_my_commands(menu("en")).await {
        tracing::warn!(%err, "setMyCommands failed");
    }
    if let Err(err) = bot.set_my_commands(menu("id")).language_code("id").await {
        tracing::debug!(%err, "setMyCommands(id) failed");
    }
    let short = "Group management bot: moderation, captcha, antispam, notes, federation.";
    if let Err(err) = bot
        .set_my_short_description()
        .short_description(short)
        .await
    {
        tracing::debug!(%err, "setMyShortDescription failed");
    }
    let long = "Ferris Assistant keeps your group clean: bans, warns, captcha, antispam, \
                auto-mod, notes and filters, federation bans, stats and a daily digest. \
                Open /help for the full command list.";
    if let Err(err) = bot.set_my_description().description(long).await {
        tracing::debug!(%err, "setMyDescription failed");
    }
}
