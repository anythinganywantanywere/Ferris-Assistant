//! Background schedulers: night mode locks, daily digests, recurring messages.

use std::time::Duration;

use ferris_db::PgPool;
use ferris_db::repo;
use teloxide::prelude::*;

pub fn spawn(bot: Bot, pool: PgPool) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(30));
        loop {
            tick.tick().await;
            night_mode(&pool).await;
            digest(&bot, &pool).await;
            recurring(&bot, &pool).await;
        }
    });
}

async fn night_mode(pool: &PgPool) {
    let Ok(modes) = repo::tasks_cfg::night_modes(pool).await else {
        return;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let minute = ((now / 60) % 1440) as i32;
    for (chat_id, start, end, types) in modes {
        if types.trim().is_empty() {
            continue;
        }
        let active = if start <= end {
            minute >= start && minute < end
        } else {
            minute >= start || minute < end
        };
        for t in types.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let _ = repo::locks::set(pool, chat_id, t, active).await;
        }
    }
}

async fn digest(bot: &Bot, pool: &PgPool) {
    let Ok(due) = repo::tasks_cfg::digest_due(pool).await else {
        return;
    };
    for (chat_id, dest) in due {
        let target: i64 = dest.trim().parse().unwrap_or(chat_id);
        let text =
            format!("Daily digest — chat {chat_id}: bot is up, moderation settings are in place.");
        if bot.send_message(ChatId(target), text).await.is_ok() {
            let _ = repo::tasks_cfg::digest_mark(pool, chat_id).await;
        }
    }
}

async fn recurring(bot: &Bot, pool: &PgPool) {
    let Ok(due) = repo::tasks_cfg::recurring_due(pool).await else {
        return;
    };
    for (id, chat_id, text, secs) in due {
        if let Ok(msg) = bot.send_message(ChatId(chat_id), &text).await {
            let _ = repo::tasks_cfg::recurring_mark(pool, id, msg.id.0 as i64, secs.max(60)).await;
        }
    }
}
