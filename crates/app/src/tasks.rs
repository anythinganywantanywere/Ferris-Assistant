//! Background schedulers: night mode locks, daily digests, recurring messages.

use std::time::Duration;

use chrono::{Timelike, Utc};
use ferris_db::PgPool;
use ferris_db::repo;
use teloxide::prelude::*;
use teloxide::types::{InputFile, ParseMode};

pub fn spawn(bot: Bot, pool: PgPool) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(30));
        loop {
            tick.tick().await;
            ferris_bot::cleanup_caches();
            if let Ok(mut conn) = pool.acquire().await {
                let got: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock(99001122)")
                    .fetch_one(&mut *conn)
                    .await
                    .unwrap_or(false);
                if got {
                    let _ = repo::spam_alerts::purge(&pool, 7).await;
                    let _ = repo::automod::purge_join_log(&pool, 180).await;
                    ferris_bot::stats::flush(&pool).await;
                    night_mode(&pool).await;
                    digest(&bot, &pool).await;
                    backups(&bot, &pool).await;
                    recurring(&bot, &pool).await;
                    let _: Result<bool, _> =
                        sqlx::query_scalar("SELECT pg_advisory_unlock(99001122)")
                            .fetch_one(&mut *conn)
                            .await;
                }
            }
        }
    });
}

async fn night_mode(pool: &PgPool) {
    let Ok(modes) = repo::tasks_cfg::night_modes(pool).await else {
        return;
    };
    for (chat_id, start, end, types) in modes {
        if types.trim().is_empty() {
            continue;
        }
        let minute = repo::ferris_extra2::timezone_get(pool, chat_id)
            .await
            .ok()
            .flatten()
            .and_then(|tz| tz.parse::<chrono_tz::Tz>().ok())
            .map(|tz| {
                let n = Utc::now().with_timezone(&tz);
                n.hour() as i32 * 60 + n.minute() as i32
            })
            .unwrap_or_else(|| {
                let n = Utc::now();
                n.hour() as i32 * 60 + n.minute() as i32
            });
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
        let target: i64 = match dest.as_str() {
            "log" => repo::logchannels::get(pool, chat_id)
                .await
                .ok()
                .flatten()
                .unwrap_or(chat_id),
            _ => chat_id,
        };
        let day = Utc::now().format("%Y-%m-%d").to_string();
        let (messages, joins, leaves) = repo::ferris::chat_stats_today(pool, chat_id)
            .await
            .unwrap_or((0, 0, 0));
        let total = repo::ferris::chat_messages_total(pool, chat_id)
            .await
            .unwrap_or(0);
        let top = repo::chat_stats::top_commands(pool, chat_id, &day, 3)
            .await
            .unwrap_or_default();
        let lang = repo::chats::get(pool, chat_id)
            .await
            .ok()
            .flatten()
            .and_then(|c| c.language)
            .unwrap_or_else(|| "en".to_string());
        let top_txt = if top.is_empty() {
            ferris_bot::i18n::t(&lang, "digest_no_commands")
        } else {
            top.iter()
                .map(|(cmd, n)| format!("/{cmd} ×{n}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let peak = repo::chat_stats::peak_hour(pool, chat_id, &day)
            .await
            .ok()
            .flatten()
            .map(|(h, n)| format!("{h:02}:00 ({n})"))
            .unwrap_or_else(|| "-".to_string());
        let text = format!(
            "{}\n{}\n{}",
            ferris_bot::i18n::t(&lang, "digest_header"),
            ferris_bot::i18n::tf(&lang, "digest_peak", &[&peak]),
            ferris_bot::i18n::tf(
                &lang,
                "digest_body",
                &[
                    &messages.to_string(),
                    &joins.to_string(),
                    &leaves.to_string(),
                    &total.to_string(),
                    &top_txt,
                ],
            )
        );
        if bot
            .send_message(ChatId(target), text)
            .parse_mode(ParseMode::Html)
            .await
            .is_ok()
        {
            let _ = repo::tasks_cfg::digest_mark(pool, chat_id).await;
        }
    }
}

/// Weekly settings backup to the chat's log channel.
async fn backups(bot: &Bot, pool: &PgPool) {
    let Ok(due) = repo::backup_cfg::due(pool).await else {
        return;
    };
    for chat_id in due {
        let target = repo::logchannels::get(pool, chat_id)
            .await
            .ok()
            .flatten()
            .unwrap_or(chat_id);
        let Ok(backup) = ferris_bot::cmd_ferris::build_backup(pool, chat_id).await else {
            continue;
        };
        let Ok(bytes) = serde_json::to_vec_pretty(&backup) else {
            continue;
        };
        if bot
            .send_document(
                ChatId(target),
                InputFile::memory(bytes).file_name("ferris-backup.json"),
            )
            .await
            .is_ok()
        {
            let _ = repo::backup_cfg::mark(pool, chat_id).await;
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
