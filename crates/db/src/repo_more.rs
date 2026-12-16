//! Additional repositories for protection / content / federation modules.

use sqlx::PgPool;

use crate::DbError;

type R<T> = Result<T, DbError>;

pub mod antiflood {
    use super::*;
    use sqlx::FromRow;

    #[derive(Debug, Clone, FromRow)]
    pub struct Antiflood {
        pub chat_id: i64,
        pub flood_limit: Option<i64>,
        pub action: Option<String>,
        pub flood_action_time: Option<i32>,
    }

    pub async fn get(pool: &PgPool, chat_id: i64) -> R<Option<Antiflood>> {
        Ok(sqlx::query_as::<_, Antiflood>(
            "SELECT chat_id, flood_limit, action, flood_action_time \
             FROM antiflood_settings WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?)
    }

    pub async fn set_limit(pool: &PgPool, chat_id: i64, limit: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO antiflood_settings (chat_id, flood_limit, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET flood_limit = EXCLUDED.flood_limit, updated_at = now()",
        )
        .bind(chat_id)
        .bind(limit)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn set_action(pool: &PgPool, chat_id: i64, action: &str, time: i32) -> R<()> {
        sqlx::query(
            "INSERT INTO antiflood_settings (chat_id, action, flood_action_time, created_at, updated_at) \
             VALUES ($1, $2, $3, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET action = EXCLUDED.action, \
               flood_action_time = EXCLUDED.flood_action_time, updated_at = now()",
        )
        .bind(chat_id)
        .bind(action)
        .bind(time)
        .execute(pool)
        .await?;
        Ok(())
    }
}

pub mod captcha {
    use super::*;

    pub async fn enabled(pool: &PgPool, chat_id: i64) -> R<bool> {
        let row: Option<(Option<bool>,)> =
            sqlx::query_as("SELECT enabled FROM captcha_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0).unwrap_or(false))
    }

    pub async fn set_enabled(pool: &PgPool, chat_id: i64, enabled: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO captcha_settings (chat_id, enabled, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = now()",
        )
        .bind(chat_id)
        .bind(enabled)
        .execute(pool)
        .await?;
        Ok(())
    }
}

pub mod logchannels {
    use super::*;

    pub async fn get(pool: &PgPool, chat_id: i64) -> R<Option<i64>> {
        let row: Option<(Option<i64>,)> =
            sqlx::query_as("SELECT log_channel_id FROM log_channels WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0))
    }

    pub async fn set(pool: &PgPool, chat_id: i64, channel_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO log_channels (chat_id, log_channel_id, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET log_channel_id = EXCLUDED.log_channel_id, updated_at = now()",
        )
        .bind(chat_id)
        .bind(channel_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn unset(pool: &PgPool, chat_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM log_channels WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}

pub mod greetings {
    use super::*;
    use sqlx::FromRow;

    #[derive(Debug, Clone, FromRow)]
    pub struct Greeting {
        pub chat_id: i64,
        pub welcome_enabled: Option<bool>,
        pub welcome_text: Option<String>,
        pub goodbye_enabled: Option<bool>,
        pub goodbye_text: Option<String>,
    }

    pub async fn get(pool: &PgPool, chat_id: i64) -> R<Option<Greeting>> {
        Ok(sqlx::query_as::<_, Greeting>(
            "SELECT chat_id, welcome_enabled, welcome_text, goodbye_enabled, goodbye_text \
             FROM greetings WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?)
    }

    pub async fn set_welcome(pool: &PgPool, chat_id: i64, text: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO greetings (chat_id, welcome_enabled, welcome_text, created_at, updated_at) \
             VALUES ($1, true, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET welcome_enabled = true, \
               welcome_text = EXCLUDED.welcome_text, updated_at = now()",
        )
        .bind(chat_id)
        .bind(text)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn reset_welcome(pool: &PgPool, chat_id: i64) -> R<()> {
        sqlx::query(
            "UPDATE greetings SET welcome_enabled = false, welcome_text = NULL, updated_at = now() \
             WHERE chat_id = $1",
        )
        .bind(chat_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn set_goodbye(pool: &PgPool, chat_id: i64, text: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO greetings (chat_id, goodbye_enabled, goodbye_text, created_at, updated_at) \
             VALUES ($1, true, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET goodbye_enabled = true, \
               goodbye_text = EXCLUDED.goodbye_text, updated_at = now()",
        )
        .bind(chat_id)
        .bind(text)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn reset_goodbye(pool: &PgPool, chat_id: i64) -> R<()> {
        sqlx::query(
            "UPDATE greetings SET goodbye_enabled = false, goodbye_text = NULL, updated_at = now() \
             WHERE chat_id = $1",
        )
        .bind(chat_id)
        .execute(pool)
        .await?;
        Ok(())
    }
}

pub mod federations {
    use super::*;

    pub async fn by_owner(pool: &PgPool, owner_id: i64) -> R<Option<String>> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT fed_id FROM federations WHERE owner_id = $1")
                .bind(owner_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0))
    }

    pub async fn get(pool: &PgPool, fed_id: &str) -> R<Option<String>> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT name FROM federations WHERE fed_id = $1")
                .bind(fed_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0))
    }

    pub async fn create(pool: &PgPool, fed_id: &str, owner_id: i64, name: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO federations (fed_id, owner_id, name, created_at, updated_at) \
             VALUES ($1, $2, $3, now(), now())",
        )
        .bind(fed_id)
        .bind(owner_id)
        .bind(name)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn chat_fed(pool: &PgPool, chat_id: i64) -> R<Option<String>> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT fed_id FROM federation_chats WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0))
    }

    pub async fn join_chat(pool: &PgPool, fed_id: &str, chat_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO federation_chats (fed_id, chat_id, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) ON CONFLICT (chat_id) DO UPDATE SET fed_id = EXCLUDED.fed_id",
        )
        .bind(fed_id)
        .bind(chat_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn leave_chat(pool: &PgPool, chat_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM federation_chats WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn ban(
        pool: &PgPool,
        fed_id: &str,
        user_id: i64,
        reason: Option<&str>,
        by: i64,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO federation_bans (fed_id, user_id, reason, banned_by, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, now(), now()) \
             ON CONFLICT (fed_id, user_id) DO UPDATE SET reason = EXCLUDED.reason, updated_at = now()",
        )
        .bind(fed_id)
        .bind(user_id)
        .bind(reason)
        .bind(by)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn unban(pool: &PgPool, fed_id: &str, user_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM federation_bans WHERE fed_id = $1 AND user_id = $2")
            .bind(fed_id)
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn chats(pool: &PgPool, fed_id: &str) -> R<Vec<i64>> {
        let rows: Vec<(i64,)> =
            sqlx::query_as("SELECT chat_id FROM federation_chats WHERE fed_id = $1")
                .bind(fed_id)
                .fetch_all(pool)
                .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }
}

pub mod bans {
    use super::*;

    pub async fn record(
        pool: &PgPool,
        chat_id: i64,
        user_id: i64,
        banned_by: i64,
        reason: Option<&str>,
        seconds: Option<i64>,
    ) -> R<()> {
        let updated = sqlx::query(
            "UPDATE ban_records SET banned_by = $3, reason = $4, created_at = now(), \
               until = CASE WHEN $5::bigint IS NULL THEN NULL ELSE now() + ($5 * interval '1 second') END \
             WHERE chat_id = $1 AND user_id = $2 AND lifted_at IS NULL",
        )
        .bind(chat_id)
        .bind(user_id)
        .bind(banned_by)
        .bind(reason)
        .bind(seconds)
        .execute(pool)
        .await?;
        if updated.rows_affected() == 0 {
            sqlx::query(
                "INSERT INTO ban_records (chat_id, user_id, banned_by, reason, source, created_at, until) \
                 VALUES ($1, $2, $3, $4, 'manual', now(), \
                   CASE WHEN $5::bigint IS NULL THEN NULL ELSE now() + ($5 * interval '1 second') END)",
            )
            .bind(chat_id)
            .bind(user_id)
            .bind(banned_by)
            .bind(reason)
            .bind(seconds)
            .execute(pool)
            .await?;
        }
        Ok(())
    }

    pub async fn lift(pool: &PgPool, chat_id: i64, user_id: i64, by: i64) -> R<()> {
        sqlx::query(
            "UPDATE ban_records SET lifted_at = now(), lifted_by = $3 \
             WHERE chat_id = $1 AND user_id = $2 AND lifted_at IS NULL",
        )
        .bind(chat_id)
        .bind(user_id)
        .bind(by)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn list(pool: &PgPool, chat_id: i64) -> R<Vec<(i64, String)>> {
        let rows: Vec<(i64, Option<String>)> = sqlx::query_as(
            "SELECT user_id, reason FROM ban_records \
             WHERE chat_id = $1 AND lifted_at IS NULL ORDER BY id DESC",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(u, r)| (u, r.unwrap_or_default()))
            .collect())
    }
}

pub mod pins {
    use super::*;

    pub async fn add(pool: &PgPool, chat_id: i64, msg_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO pins (chat_id, msg_id, created_at, updated_at) VALUES ($1, $2, now(), now())",
        )
        .bind(chat_id)
        .bind(msg_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn remove(pool: &PgPool, chat_id: i64, msg_id: i64) -> R<()> {
        sqlx::query("DELETE FROM pins WHERE chat_id = $1 AND msg_id = $2")
            .bind(chat_id)
            .bind(msg_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn clear(pool: &PgPool, chat_id: i64) -> R<()> {
        sqlx::query("DELETE FROM pins WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn list(pool: &PgPool, chat_id: i64) -> R<Vec<i64>> {
        let rows: Vec<(i64,)> =
            sqlx::query_as("SELECT msg_id FROM pins WHERE chat_id = $1 ORDER BY msg_id")
                .bind(chat_id)
                .fetch_all(pool)
                .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }
}

pub mod fed_extra {
    use super::*;

    pub async fn owner(pool: &PgPool, fed_id: &str) -> R<Option<i64>> {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT owner_id FROM federations WHERE fed_id = $1")
                .bind(fed_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0))
    }

    pub async fn bans(pool: &PgPool, fed_id: &str) -> R<Vec<(i64, String)>> {
        let rows: Vec<(i64, Option<String>)> = sqlx::query_as(
            "SELECT user_id, reason FROM federation_bans WHERE fed_id = $1 ORDER BY id DESC",
        )
        .bind(fed_id)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(u, r)| (u, r.unwrap_or_default()))
            .collect())
    }

    pub async fn add_admin(pool: &PgPool, fed_id: &str, user_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO federation_admins (fed_id, user_id, created_at) VALUES ($1, $2, now()) \
             ON CONFLICT (fed_id, user_id) DO NOTHING",
        )
        .bind(fed_id)
        .bind(user_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn remove_admin(pool: &PgPool, fed_id: &str, user_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM federation_admins WHERE fed_id = $1 AND user_id = $2")
            .bind(fed_id)
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn admins(pool: &PgPool, fed_id: &str) -> R<Vec<i64>> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT user_id FROM federation_admins WHERE fed_id = $1 ORDER BY user_id",
        )
        .bind(fed_id)
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }
}

pub mod reports {
    use super::*;

    pub async fn create(
        pool: &PgPool,
        chat_id: i64,
        reported_user_id: i64,
        reported_message_id: i64,
        reporter_id: i64,
        reason: &str,
    ) -> R<i64> {
        let row: (i64,) = sqlx::query_as(
            "INSERT INTO reports (chat_id, reported_user_id, reported_message_id, reporter_id, \
               reason, status, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, 'open', now(), now()) RETURNING id",
        )
        .bind(chat_id)
        .bind(reported_user_id)
        .bind(reported_message_id)
        .bind(reporter_id)
        .bind(reason)
        .fetch_one(pool)
        .await?;
        Ok(row.0)
    }

    pub async fn recent(pool: &PgPool, chat_id: i64) -> R<Vec<(i64, String, String)>> {
        let rows: Vec<(i64, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT reported_user_id, reason, status FROM reports \
             WHERE chat_id = $1 ORDER BY id DESC LIMIT 20",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(u, r, s)| (u, r.unwrap_or_default(), s.unwrap_or_default()))
            .collect())
    }
}

pub mod captcha_cfg {
    use super::*;

    pub async fn set_mode(pool: &PgPool, chat_id: i64, mode: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO captcha_settings (chat_id, captcha_mode, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET captcha_mode = EXCLUDED.captcha_mode, updated_at = now()",
        )
        .bind(chat_id)
        .bind(mode)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn get_mode(pool: &PgPool, chat_id: i64) -> R<Option<String>> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT captcha_mode FROM captcha_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0))
    }

    pub async fn get_max_attempts(pool: &PgPool, chat_id: i64) -> R<Option<i32>> {
        let row: Option<(Option<i32>,)> =
            sqlx::query_as("SELECT max_attempts FROM captcha_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0))
    }

    pub async fn get_failure_action(pool: &PgPool, chat_id: i64) -> R<Option<String>> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT failure_action FROM captcha_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0))
    }

    pub async fn get_timeout(pool: &PgPool, chat_id: i64) -> R<Option<i32>> {
        let row: Option<(Option<i32>,)> =
            sqlx::query_as("SELECT timeout FROM captcha_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0))
    }

    pub async fn set_timeout(pool: &PgPool, chat_id: i64, timeout: i32) -> R<()> {
        sqlx::query(
            "INSERT INTO captcha_settings (chat_id, timeout, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET timeout = EXCLUDED.timeout, updated_at = now()",
        )
        .bind(chat_id)
        .bind(timeout)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn set_action(pool: &PgPool, chat_id: i64, action: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO captcha_settings (chat_id, failure_action, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET failure_action = EXCLUDED.failure_action, updated_at = now()",
        )
        .bind(chat_id)
        .bind(action)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn set_max_attempts(pool: &PgPool, chat_id: i64, max_attempts: i32) -> R<()> {
        sqlx::query(
            "INSERT INTO captcha_settings (chat_id, max_attempts, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET max_attempts = EXCLUDED.max_attempts, updated_at = now()",
        )
        .bind(chat_id)
        .bind(max_attempts)
        .execute(pool)
        .await?;
        Ok(())
    }
}

pub mod ferris {
    use super::*;

    pub async fn gban_add(pool: &PgPool, user_id: i64, reason: &str, by: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO gbans (user_id, reason, banned_by) VALUES ($1, $2, $3) \
             ON CONFLICT (user_id) DO UPDATE SET reason = EXCLUDED.reason, banned_by = EXCLUDED.banned_by",
        )
        .bind(user_id)
        .bind(reason)
        .bind(by)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn gban_remove(pool: &PgPool, user_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM gbans WHERE user_id = $1")
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn gban_reason(pool: &PgPool, user_id: i64) -> R<Option<String>> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT reason FROM gbans WHERE user_id = $1")
                .bind(user_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0.unwrap_or_else(|| "no reason".to_string())))
    }

    pub async fn gban_list(pool: &PgPool) -> R<Vec<(i64, String, String)>> {
        let rows: Vec<(i64, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT user_id, reason, banned_by::text FROM gbans ORDER BY created_at DESC",
        )
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(u, r, b)| (u, r.unwrap_or_default(), b.unwrap_or_default()))
            .collect())
    }

    pub async fn afk_set(pool: &PgPool, user_id: i64, chat_id: i64, reason: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO afk_users (user_id, chat_id, reason, since) VALUES ($1, $2, $3, now()) \
             ON CONFLICT (user_id) DO UPDATE SET chat_id = EXCLUDED.chat_id, reason = EXCLUDED.reason, since = now()",
        )
        .bind(user_id)
        .bind(chat_id)
        .bind(reason)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn afk_get(pool: &PgPool, user_id: i64) -> R<Option<String>> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT reason FROM afk_users WHERE user_id = $1")
                .bind(user_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0.unwrap_or_default()))
    }

    pub async fn afk_clear(pool: &PgPool, user_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM afk_users WHERE user_id = $1")
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn bl_action(pool: &PgPool, chat_id: i64) -> R<String> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT action FROM blacklist_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0).unwrap_or_else(|| "delete".to_string()))
    }

    pub async fn bl_set_action(pool: &PgPool, chat_id: i64, action: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO blacklist_settings (chat_id, action, updated_at) VALUES ($1, $2, now()) \
             ON CONFLICT (chat_id) DO UPDATE SET action = EXCLUDED.action, updated_at = now()",
        )
        .bind(chat_id)
        .bind(action)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn sticker_add(pool: &PgPool, chat_id: i64, sticker_id: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO sticker_bl (chat_id, sticker_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(chat_id)
        .bind(sticker_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn sticker_remove(pool: &PgPool, chat_id: i64, sticker_id: &str) -> R<bool> {
        let res = sqlx::query("DELETE FROM sticker_bl WHERE chat_id = $1 AND sticker_id = $2")
            .bind(chat_id)
            .bind(sticker_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn sticker_list(pool: &PgPool, chat_id: i64) -> R<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT sticker_id FROM sticker_bl WHERE chat_id = $1 ORDER BY sticker_id",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    pub async fn sticker_has(pool: &PgPool, chat_id: i64, sticker_id: &str) -> R<bool> {
        let row: Option<(i32,)> =
            sqlx::query_as("SELECT 1 FROM sticker_bl WHERE chat_id = $1 AND sticker_id = $2")
                .bind(chat_id)
                .bind(sticker_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.is_some())
    }

    pub async fn sticker_action(pool: &PgPool, chat_id: i64) -> R<String> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT action FROM sticker_bl_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0).unwrap_or_else(|| "delete".to_string()))
    }

    pub async fn sticker_set_action(pool: &PgPool, chat_id: i64, action: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO sticker_bl_settings (chat_id, action, updated_at) VALUES ($1, $2, now()) \
             ON CONFLICT (chat_id) DO UPDATE SET action = EXCLUDED.action, updated_at = now()",
        )
        .bind(chat_id)
        .bind(action)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn cleaner_get(pool: &PgPool, chat_id: i64) -> R<(bool, bool)> {
        let row: Option<(Option<bool>, Option<bool>)> = sqlx::query_as(
            "SELECT cleanservice, cleanbluetext FROM cleaner_settings WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(row
            .map(|(a, b)| (a.unwrap_or(false), b.unwrap_or(false)))
            .unwrap_or((false, false)))
    }

    pub async fn cleaner_set(
        pool: &PgPool,
        chat_id: i64,
        cleanservice: bool,
        cleanbluetext: bool,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO cleaner_settings (chat_id, cleanservice, cleanbluetext, updated_at) \
             VALUES ($1, $2, $3, now()) \
             ON CONFLICT (chat_id) DO UPDATE SET cleanservice = EXCLUDED.cleanservice, \
               cleanbluetext = EXCLUDED.cleanbluetext, updated_at = now()",
        )
        .bind(chat_id)
        .bind(cleanservice)
        .bind(cleanbluetext)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn reaction_add(pool: &PgPool, chat_id: i64, keyword: &str, emoji: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO reactions_extra (chat_id, keyword, emoji) VALUES ($1, $2, $3) \
             ON CONFLICT (chat_id, keyword) DO UPDATE SET emoji = EXCLUDED.emoji",
        )
        .bind(chat_id)
        .bind(keyword)
        .bind(emoji)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn reaction_remove(pool: &PgPool, chat_id: i64, keyword: &str) -> R<bool> {
        let res = sqlx::query("DELETE FROM reactions_extra WHERE chat_id = $1 AND keyword = $2")
            .bind(chat_id)
            .bind(keyword)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn reaction_list(pool: &PgPool, chat_id: i64) -> R<Vec<(String, String)>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT keyword, emoji FROM reactions_extra WHERE chat_id = $1 ORDER BY keyword",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn reaction_clear(pool: &PgPool, chat_id: i64) -> R<()> {
        sqlx::query("DELETE FROM reactions_extra WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn bio_set(pool: &PgPool, user_id: i64, bio: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO user_info (user_id, bio, updated_at) VALUES ($1, $2, now()) \
             ON CONFLICT (user_id) DO UPDATE SET bio = EXCLUDED.bio, updated_at = now()",
        )
        .bind(user_id)
        .bind(bio)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn bio_get(pool: &PgPool, user_id: i64) -> R<Option<String>> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT bio FROM user_info WHERE user_id = $1")
                .bind(user_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0))
    }

    pub async fn fed_del(pool: &PgPool, fed_id: &str) -> R<bool> {
        sqlx::query("DELETE FROM federation_bans WHERE fed_id = $1")
            .bind(fed_id)
            .execute(pool)
            .await?;
        sqlx::query("DELETE FROM federation_chats WHERE fed_id = $1")
            .bind(fed_id)
            .execute(pool)
            .await?;
        sqlx::query("DELETE FROM federation_admins WHERE fed_id = $1")
            .bind(fed_id)
            .execute(pool)
            .await?;
        let res = sqlx::query("DELETE FROM federations WHERE fed_id = $1")
            .bind(fed_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn fed_rules(pool: &PgPool, fed_id: &str) -> R<Option<String>> {
        let row: Option<(Option<String>,)> =
            sqlx::query_as("SELECT rules FROM federations WHERE fed_id = $1")
                .bind(fed_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0))
    }

    pub async fn fed_set_rules(pool: &PgPool, fed_id: &str, rules: &str) -> R<()> {
        sqlx::query("UPDATE federations SET rules = $2 WHERE fed_id = $1")
            .bind(fed_id)
            .bind(rules)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn conn_set(pool: &PgPool, user_id: i64, chat_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO connection (user_id, chat_id, connected, created_at, updated_at) \
             VALUES ($1, $2, true, now(), now()) \
             ON CONFLICT (user_id, chat_id) DO UPDATE SET connected = true, updated_at = now()",
        )
        .bind(user_id)
        .bind(chat_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn conn_clear(pool: &PgPool, user_id: i64) -> R<u64> {
        let res = sqlx::query(
            "UPDATE connection SET connected = false, updated_at = now() WHERE user_id = $1",
        )
        .bind(user_id)
        .execute(pool)
        .await?;
        Ok(res.rows_affected())
    }

    pub async fn conn_get(pool: &PgPool, user_id: i64) -> R<Option<i64>> {
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT chat_id FROM connection WHERE user_id = $1 AND connected = true ORDER BY id DESC LIMIT 1",
        )
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
        Ok(row.map(|r| r.0))
    }

    pub async fn conn_allow(pool: &PgPool, chat_id: i64, allow: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO connection_settings (chat_id, allow_connect, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET allow_connect = $2, updated_at = now()",
        )
        .bind(chat_id)
        .bind(allow)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn conn_allowed(pool: &PgPool, chat_id: i64) -> R<bool> {
        let row: Option<(Option<bool>,)> =
            sqlx::query_as("SELECT allow_connect FROM connection_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0).unwrap_or(true))
    }

    pub async fn dev_set(pool: &PgPool, user_id: i64, is_dev: bool, sudo: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO devs (user_id, is_dev, sudo, created_at, updated_at) \
             VALUES ($1, $2, $3, now(), now()) \
             ON CONFLICT (user_id) DO UPDATE SET is_dev = EXCLUDED.is_dev, sudo = EXCLUDED.sudo, updated_at = now()",
        )
        .bind(user_id)
        .bind(is_dev)
        .bind(sudo)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn dev_list(pool: &PgPool) -> R<Vec<(i64, bool, bool)>> {
        let rows: Vec<(i64, Option<bool>, Option<bool>)> =
            sqlx::query_as("SELECT user_id, is_dev, sudo FROM devs ORDER BY user_id")
                .fetch_all(pool)
                .await?;
        Ok(rows
            .into_iter()
            .map(|(u, d, s)| (u, d.unwrap_or(false), s.unwrap_or(false)))
            .collect())
    }

    pub async fn chat_stats_today(pool: &PgPool, chat_id: i64) -> R<(i64, i64, i64)> {
        let row = sqlx::query_as::<_, (i64, i64, i64)>(
            "SELECT COALESCE(SUM(messages),0), COALESCE(SUM(joins),0), COALESCE(SUM(leaves),0) FROM chat_daily_stats WHERE chat_id = $1 AND day = to_char(CURRENT_DATE,'YYYY-MM-DD')",
        )
        .bind(chat_id)
        .fetch_one(pool)
        .await?;
        Ok(row)
    }

    pub async fn chat_messages_total(pool: &PgPool, chat_id: i64) -> R<i64> {
        let row = sqlx::query_as::<_, (i64,)>(
            "SELECT COALESCE(SUM(messages),0) FROM chat_daily_stats WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_one(pool)
        .await?;
        Ok(row.0)
    }

    pub async fn user_count(pool: &PgPool) -> R<i64> {
        let row: (i64,) = sqlx::query_as("SELECT count(*) FROM users")
            .fetch_one(pool)
            .await?;
        Ok(row.0)
    }

    pub async fn chat_count(pool: &PgPool) -> R<i64> {
        let row: (i64,) = sqlx::query_as("SELECT count(*) FROM chats")
            .fetch_one(pool)
            .await?;
        Ok(row.0)
    }
}

pub mod ferris_extra {
    use super::*;

    pub async fn warns_reset_all(pool: &PgPool, chat_id: i64) -> R<u64> {
        let res = sqlx::query("DELETE FROM warns_users WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn warns_set_expiry(pool: &PgPool, chat_id: i64, secs: i32) -> R<()> {
        sqlx::query(
            "INSERT INTO warns_settings (chat_id, warn_expiry, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET warn_expiry = EXCLUDED.warn_expiry, updated_at = now()",
        )
        .bind(chat_id)
        .bind(secs)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn notes_clear_all(pool: &PgPool, chat_id: i64) -> R<u64> {
        let res = sqlx::query("DELETE FROM notes WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn note_toggle_private(pool: &PgPool, chat_id: i64, name: &str) -> R<Option<bool>> {
        let row: Option<(Option<bool>,)> = sqlx::query_as(
            "UPDATE notes SET private_only = NOT COALESCE(private_only, false), updated_at = now() \
             WHERE chat_id = $1 AND note_name = $2 RETURNING private_only",
        )
        .bind(chat_id)
        .bind(name)
        .fetch_optional(pool)
        .await?;
        Ok(row.and_then(|r| r.0))
    }

    pub async fn bl_set_action(pool: &PgPool, chat_id: i64, word: &str, action: &str) -> R<bool> {
        let res = sqlx::query(
            "UPDATE blacklists SET action = $3, updated_at = now() WHERE chat_id = $1 AND word = $2",
        )
        .bind(chat_id)
        .bind(word)
        .bind(action)
        .execute(pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn bl_clear_all(pool: &PgPool, chat_id: i64) -> R<u64> {
        let res = sqlx::query("DELETE FROM blacklists WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn disable_remove(pool: &PgPool, chat_id: i64, command: &str) -> R<bool> {
        let res = sqlx::query("DELETE FROM disable WHERE chat_id = $1 AND command = $2")
            .bind(chat_id)
            .bind(command)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn captcha_clear(pool: &PgPool, chat_id: i64) -> R<u64> {
        let res = sqlx::query("DELETE FROM captcha_attempts WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn captcha_pending(pool: &PgPool, chat_id: i64) -> R<i64> {
        let row: (i64,) =
            sqlx::query_as("SELECT count(*) FROM captcha_attempts WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_one(pool)
                .await?;
        Ok(row.0)
    }
}

pub mod ferris_extra2 {
    use super::*;

    /// Toggle an `enabled` boolean on one of the known settings tables.
    pub async fn toggle_enabled(pool: &PgPool, table: &str, chat_id: i64) -> R<bool> {
        let sql = match table {
            "digest_settings" => {
                "UPDATE digest_settings SET enabled = NOT COALESCE(enabled,false), updated_at = now() WHERE chat_id = $1 RETURNING enabled"
            }
            "night_mode_settings" => {
                "UPDATE night_mode_settings SET enabled = NOT COALESCE(enabled,false) WHERE chat_id = $1 RETURNING enabled"
            }
            "probation_settings" => {
                "UPDATE probation_settings SET enabled = NOT COALESCE(enabled,false), updated_at = now() WHERE chat_id = $1 RETURNING enabled"
            }
            "ai_spam_settings" => {
                "UPDATE ai_spam_settings SET enabled = NOT COALESCE(enabled,false), updated_at = now() WHERE chat_id = $1 RETURNING enabled"
            }
            "spam_db_settings" => {
                "UPDATE spam_db_settings SET enabled = NOT COALESCE(enabled,false), updated_at = now() WHERE chat_id = $1 RETURNING enabled"
            }
            "spam_filter_settings" => {
                "UPDATE spam_filter_settings SET mode = CASE WHEN COALESCE(mode,'off')='off' THEN 'on' ELSE 'off' END, updated_at = now() WHERE chat_id = $1 RETURNING (mode='on')"
            }
            "ephemeral_settings" => {
                "UPDATE ephemeral_settings SET enabled = NOT COALESCE(enabled,false), updated_at = now() WHERE chat_id = $1 RETURNING enabled"
            }
            _ => return Ok(false),
        };
        let row: Option<(Option<bool>,)> = sqlx::query_as(sql)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        if let Some((v,)) = row {
            return Ok(v.unwrap_or(false));
        }
        // no row yet: create with enabled = true
        let insert = match table {
            "digest_settings" => "INSERT INTO digest_settings (chat_id, enabled) VALUES ($1, true)",
            "night_mode_settings" => {
                "INSERT INTO night_mode_settings (chat_id, enabled) VALUES ($1, true)"
            }
            "probation_settings" => {
                "INSERT INTO probation_settings (chat_id, enabled) VALUES ($1, true)"
            }
            "ai_spam_settings" => {
                "INSERT INTO ai_spam_settings (chat_id, enabled) VALUES ($1, true)"
            }
            "spam_db_settings" => {
                "INSERT INTO spam_db_settings (chat_id, enabled) VALUES ($1, true)"
            }
            "spam_filter_settings" => {
                "INSERT INTO spam_filter_settings (chat_id, mode) VALUES ($1, 'on')"
            }
            "ephemeral_settings" => {
                "INSERT INTO ephemeral_settings (chat_id, enabled) VALUES ($1, true)"
            }
            _ => return Ok(false),
        };
        sqlx::query(insert).bind(chat_id).execute(pool).await?;
        Ok(true)
    }

    pub async fn rules_toggle_private(pool: &PgPool, chat_id: i64) -> R<bool> {
        let row: Option<(Option<bool>,)> = sqlx::query_as(
            "UPDATE rules SET private = NOT COALESCE(private,false), updated_at = now() WHERE chat_id = $1 RETURNING private",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(row.and_then(|r| r.0).unwrap_or(false))
    }

    pub async fn rules_set_btn(pool: &PgPool, chat_id: i64, btn: Option<&str>) -> R<()> {
        sqlx::query(
            "INSERT INTO rules (chat_id, rules_btn, created_at, updated_at) VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET rules_btn = EXCLUDED.rules_btn, updated_at = now()",
        )
        .bind(chat_id)
        .bind(btn)
        .execute(pool)
        .await?;
        Ok(())
    }

    async fn greeting_toggle(pool: &PgPool, chat_id: i64, col: &str) -> R<bool> {
        let sql_upd = match col {
            "auto_approve" => {
                "UPDATE greetings SET auto_approve = NOT COALESCE(auto_approve,false), updated_at = now() WHERE chat_id = $1 RETURNING auto_approve"
            }
            "welcome_clean_old" => {
                "UPDATE greetings SET welcome_clean_old = NOT COALESCE(welcome_clean_old,false), updated_at = now() WHERE chat_id = $1 RETURNING welcome_clean_old"
            }
            _ => {
                "UPDATE greetings SET goodbye_clean_old = NOT COALESCE(goodbye_clean_old,false), updated_at = now() WHERE chat_id = $1 RETURNING goodbye_clean_old"
            }
        };
        let row: Option<(Option<bool>,)> = sqlx::query_as(sql_upd)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        if let Some((v,)) = row {
            return Ok(v.unwrap_or(false));
        }
        let sql_ins = match col {
            "auto_approve" => {
                "INSERT INTO greetings (chat_id, auto_approve, created_at, updated_at) VALUES ($1, true, now(), now())"
            }
            "welcome_clean_old" => {
                "INSERT INTO greetings (chat_id, welcome_clean_old, created_at, updated_at) VALUES ($1, true, now(), now())"
            }
            _ => {
                "INSERT INTO greetings (chat_id, goodbye_clean_old, created_at, updated_at) VALUES ($1, true, now(), now())"
            }
        };
        sqlx::query(sql_ins).bind(chat_id).execute(pool).await?;
        Ok(true)
    }

    pub async fn greeting_autoapprove(pool: &PgPool, chat_id: i64) -> R<bool> {
        greeting_toggle(pool, chat_id, "auto_approve").await
    }
    pub async fn greeting_cleanwelcome(pool: &PgPool, chat_id: i64) -> R<bool> {
        greeting_toggle(pool, chat_id, "welcome_clean_old").await
    }
    pub async fn greeting_cleangoodbye(pool: &PgPool, chat_id: i64) -> R<bool> {
        greeting_toggle(pool, chat_id, "goodbye_clean_old").await
    }

    pub type LogRow = (i64, bool, bool, bool, bool, bool, bool, bool);
    type LogRowRaw = (
        i64,
        Option<bool>,
        Option<bool>,
        Option<bool>,
        Option<bool>,
        Option<bool>,
        Option<bool>,
        Option<bool>,
    );

    pub async fn log_row(pool: &PgPool, chat_id: i64) -> R<Option<LogRow>> {
        let row: Option<LogRowRaw> =
            sqlx::query_as(
                "SELECT log_channel_id, cat_settings, cat_admin, cat_user, cat_automated, cat_reports, cat_other, cat_warns \
                 FROM log_channels WHERE chat_id = $1",
            )
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map(|r| {
            (
                r.0,
                r.1.unwrap_or(false),
                r.2.unwrap_or(false),
                r.3.unwrap_or(false),
                r.4.unwrap_or(false),
                r.5.unwrap_or(false),
                r.6.unwrap_or(false),
                r.7.unwrap_or(false),
            )
        }))
    }

    pub async fn pin_toggle(pool: &PgPool, chat_id: i64, col: &str) -> R<bool> {
        let sel = match col {
            "anti_channel_pin" => {
                "SELECT anti_channel_pin FROM pins WHERE chat_id = $1 AND msg_id = 0"
            }
            _ => "SELECT clean_linked FROM pins WHERE chat_id = $1 AND msg_id = 0",
        };
        let cur: Option<(Option<bool>,)> = sqlx::query_as(sel)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        let new_val = !cur.and_then(|r| r.0).unwrap_or(false);
        let upd = match col {
            "anti_channel_pin" => {
                "UPDATE pins SET anti_channel_pin = $2, updated_at = now() WHERE chat_id = $1 AND msg_id = 0"
            }
            _ => {
                "UPDATE pins SET clean_linked = $2, updated_at = now() WHERE chat_id = $1 AND msg_id = 0"
            }
        };
        let res = sqlx::query(upd)
            .bind(chat_id)
            .bind(new_val)
            .execute(pool)
            .await?;
        if res.rows_affected() == 0 {
            let ins = match col {
                "anti_channel_pin" => {
                    "INSERT INTO pins (chat_id, msg_id, anti_channel_pin, created_at, updated_at) VALUES ($1, 0, $2, now(), now())"
                }
                _ => {
                    "INSERT INTO pins (chat_id, msg_id, clean_linked, created_at, updated_at) VALUES ($1, 0, $2, now(), now())"
                }
            };
            sqlx::query(ins)
                .bind(chat_id)
                .bind(new_val)
                .execute(pool)
                .await?;
        }
        Ok(new_val)
    }

    pub async fn timezone_set(pool: &PgPool, chat_id: i64, tz: &str) -> R<()> {
        let res = sqlx::query(
            "UPDATE chat_timezones SET timezone = $2, updated_at = now() WHERE chat_id = $1",
        )
        .bind(chat_id)
        .bind(tz)
        .execute(pool)
        .await?;
        if res.rows_affected() == 0 {
            sqlx::query("INSERT INTO chat_timezones (chat_id, timezone, created_at, updated_at) VALUES ($1, $2, now(), now())")
                .bind(chat_id).bind(tz).execute(pool).await?;
        }
        Ok(())
    }

    pub async fn timezone_get(pool: &PgPool, chat_id: i64) -> R<Option<String>> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT timezone FROM chat_timezones WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0))
    }

    pub async fn approve(
        pool: &PgPool,
        chat_id: i64,
        user_id: i64,
        by: i64,
        reason: &str,
    ) -> R<()> {
        sqlx::query("DELETE FROM approved_users WHERE chat_id = $1 AND user_id = $2")
            .bind(chat_id)
            .bind(user_id)
            .execute(pool)
            .await?;
        sqlx::query("INSERT INTO approved_users (chat_id, user_id, approved_by, reason, created_at, updated_at) VALUES ($1, $2, $3, $4, now(), now())")
            .bind(chat_id).bind(user_id).bind(by).bind(reason).execute(pool).await?;
        Ok(())
    }

    pub async fn unapprove(pool: &PgPool, chat_id: i64, user_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM approved_users WHERE chat_id = $1 AND user_id = $2")
            .bind(chat_id)
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn approved_list(pool: &PgPool, chat_id: i64) -> R<Vec<(i64, String)>> {
        let rows: Vec<(i64, Option<String>)> = sqlx::query_as(
            "SELECT user_id, reason FROM approved_users WHERE chat_id = $1 ORDER BY id DESC",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(u, r)| (u, r.unwrap_or_default()))
            .collect())
    }

    pub async fn approved_clear(pool: &PgPool, chat_id: i64) -> R<u64> {
        let res = sqlx::query("DELETE FROM approved_users WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn antiraid_set(pool: &PgPool, chat_id: i64, field: &str, val: i32) -> R<()> {
        let (sel, upd, ins) = match field {
            "raid_time" => (
                "SELECT raid_time FROM antiraid_settings WHERE chat_id = $1",
                "UPDATE antiraid_settings SET raid_time = $2, updated_at = now() WHERE chat_id = $1",
                "INSERT INTO antiraid_settings (chat_id, raid_time, created_at, updated_at) VALUES ($1, $2, now(), now())",
            ),
            "raid_action_time" => (
                "SELECT raid_action_time FROM antiraid_settings WHERE chat_id = $1",
                "UPDATE antiraid_settings SET raid_action_time = $2, updated_at = now() WHERE chat_id = $1",
                "INSERT INTO antiraid_settings (chat_id, raid_action_time, created_at, updated_at) VALUES ($1, $2, now(), now())",
            ),
            _ => (
                "SELECT auto_antiraid_threshold FROM antiraid_settings WHERE chat_id = $1",
                "UPDATE antiraid_settings SET auto_antiraid_threshold = $2, updated_at = now() WHERE chat_id = $1",
                "INSERT INTO antiraid_settings (chat_id, auto_antiraid_threshold, created_at, updated_at) VALUES ($1, $2, now(), now())",
            ),
        };
        let has: Option<(Option<i32>,)> = sqlx::query_as(sel)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        if has.is_some() {
            sqlx::query(upd)
                .bind(chat_id)
                .bind(val)
                .execute(pool)
                .await?;
        } else {
            sqlx::query(ins)
                .bind(chat_id)
                .bind(val)
                .execute(pool)
                .await?;
        }
        Ok(())
    }

    pub async fn antiraid_get(
        pool: &PgPool,
        chat_id: i64,
    ) -> R<Option<(Option<i32>, Option<i32>, Option<i32>)>> {
        Ok(sqlx::query_as("SELECT raid_time, raid_action_time, auto_antiraid_threshold FROM antiraid_settings WHERE chat_id = $1")
            .bind(chat_id).fetch_optional(pool).await?)
    }

    pub async fn spam_samples_count(pool: &PgPool, chat_id: i64) -> R<i64> {
        let row: (i64,) = sqlx::query_as("SELECT count(*) FROM spam_samples WHERE chat_id = $1")
            .bind(chat_id)
            .fetch_one(pool)
            .await?;
        Ok(row.0)
    }

    pub async fn spam_samples_clear(pool: &PgPool, chat_id: i64) -> R<u64> {
        let res = sqlx::query("DELETE FROM spam_samples WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected())
    }

    pub async fn fed_rename(pool: &PgPool, fed_id: &str, name: &str) -> R<()> {
        sqlx::query("UPDATE federations SET name = $2, updated_at = now() WHERE fed_id = $1")
            .bind(fed_id)
            .bind(name)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn fed_toggle(pool: &PgPool, fed_id: &str, col: &str) -> R<bool> {
        let sql = match col {
            "require_reason" => {
                "UPDATE federations SET require_reason = NOT COALESCE(require_reason,false), updated_at = now() WHERE fed_id = $1 RETURNING require_reason"
            }
            _ => {
                "UPDATE federations SET notify_owner = NOT COALESCE(notify_owner,false), updated_at = now() WHERE fed_id = $1 RETURNING notify_owner"
            }
        };
        let row: Option<(Option<bool>,)> = sqlx::query_as(sql)
            .bind(fed_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.and_then(|r| r.0).unwrap_or(false))
    }

    pub async fn fed_set_log(pool: &PgPool, fed_id: &str, log_chat: Option<i64>) -> R<()> {
        sqlx::query(
            "UPDATE federations SET log_chat_id = $2, updated_at = now() WHERE fed_id = $1",
        )
        .bind(fed_id)
        .bind(log_chat.unwrap_or(0))
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn fed_quiet_toggle(pool: &PgPool, chat_id: i64) -> R<bool> {
        let row: Option<(Option<bool>,)> = sqlx::query_as(
            "UPDATE federation_chats SET quiet = NOT COALESCE(quiet,false), updated_at = now() WHERE chat_id = $1 RETURNING quiet",
        )
        .bind(chat_id).fetch_optional(pool).await?;
        Ok(row.and_then(|r| r.0).unwrap_or(false))
    }

    pub async fn fed_my(pool: &PgPool, owner_id: i64) -> R<Vec<(String, String)>> {
        let rows: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT fed_id, name FROM federations WHERE owner_id = $1 ORDER BY created_at",
        )
        .bind(owner_id)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(f, n)| (f, n.unwrap_or_default()))
            .collect())
    }

    pub async fn fed_subs(pool: &PgPool, fed_id: &str) -> R<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT subscribed_fed_id FROM federation_subs WHERE fed_id = $1 ORDER BY id",
        )
        .bind(fed_id)
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    pub async fn fed_sub(pool: &PgPool, fed_id: &str, target: &str) -> R<()> {
        sqlx::query("INSERT INTO federation_subs (fed_id, subscribed_fed_id, created_at) VALUES ($1, $2, now())")
            .bind(fed_id).bind(target).execute(pool).await?;
        Ok(())
    }

    pub async fn fed_unsub(pool: &PgPool, fed_id: &str, target: &str) -> R<bool> {
        let res =
            sqlx::query("DELETE FROM federation_subs WHERE fed_id = $1 AND subscribed_fed_id = $2")
                .bind(fed_id)
                .bind(target)
                .execute(pool)
                .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn fed_counts(pool: &PgPool, fed_id: &str) -> R<(i64, i64, i64)> {
        let chats: (i64,) =
            sqlx::query_as("SELECT count(*) FROM federation_chats WHERE fed_id = $1")
                .bind(fed_id)
                .fetch_one(pool)
                .await?;
        let bans: (i64,) = sqlx::query_as("SELECT count(*) FROM federation_bans WHERE fed_id = $1")
            .bind(fed_id)
            .fetch_one(pool)
            .await?;
        let admins: (i64,) =
            sqlx::query_as("SELECT count(*) FROM federation_admins WHERE fed_id = $1")
                .bind(fed_id)
                .fetch_one(pool)
                .await?;
        Ok((chats.0, bans.0, admins.0))
    }
}

pub mod antispam_cfg {
    use super::*;

    pub type SpamCfg = (String, f64, bool, String, bool, bool, bool, bool);

    /// Aggregated antispam switches for a chat:
    /// (filter_mode, threshold, spamdb_enabled, spamdb_action,
    ///  check_cas, check_lols, check_shared, ai_enabled)
    pub async fn cfg(pool: &PgPool, chat_id: i64) -> R<SpamCfg> {
        let f: Option<(String, f64)> =
            sqlx::query_as("SELECT mode, threshold FROM spam_filter_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        let d: Option<(bool, String, bool, bool, bool)> = sqlx::query_as(
            "SELECT enabled, action, check_cas, check_lols, check_shared \
             FROM spam_db_settings WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        let a: Option<(bool,)> =
            sqlx::query_as("SELECT enabled FROM ai_spam_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok((
            f.as_ref()
                .map(|x| x.0.clone())
                .unwrap_or_else(|| "off".into()),
            f.as_ref().map(|x| x.1).unwrap_or(0.85),
            d.as_ref().map(|x| x.0).unwrap_or(false),
            d.as_ref()
                .map(|x| x.1.clone())
                .unwrap_or_else(|| "ban".into()),
            d.as_ref().map(|x| x.2).unwrap_or(false),
            d.as_ref().map(|x| x.3).unwrap_or(false),
            d.as_ref().map(|x| x.4).unwrap_or(false),
            a.map(|x| x.0).unwrap_or(false),
        ))
    }

    pub async fn samples(pool: &PgPool, chat_id: i64) -> R<Vec<(String, String)>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT label, normalized FROM spam_samples WHERE chat_id = $1 ORDER BY id DESC LIMIT 400",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn sample_add(
        pool: &PgPool,
        chat_id: i64,
        label: &str,
        text: &str,
        normalized: &str,
        hash: &str,
        sender_id: i64,
        added_by: i64,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO spam_samples \
             (chat_id, label, text, normalized, content_hash, sender_id, added_by, owner_id, admin_ids) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, 0, '') \
             ON CONFLICT (chat_id, content_hash) DO UPDATE SET \
             label = EXCLUDED.label, text = EXCLUDED.text, normalized = EXCLUDED.normalized",
        )
        .bind(chat_id)
        .bind(label)
        .bind(text)
        .bind(normalized)
        .bind(hash)
        .bind(sender_id)
        .bind(added_by)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn shared_spam_exists(pool: &PgPool, hash: &str, chat_id: i64) -> R<bool> {
        let row: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM spam_samples \
             WHERE content_hash = $1 AND label = 'spam' AND chat_id <> $2)",
        )
        .bind(hash)
        .bind(chat_id)
        .fetch_one(pool)
        .await?;
        Ok(row.0)
    }
}

pub mod features_extra {
    use super::*;

    pub async fn warns_expiry(pool: &PgPool, chat_id: i64) -> R<i64> {
        let row: Option<(Option<i32>,)> =
            sqlx::query_as("SELECT warn_expiry FROM warns_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0).unwrap_or(0) as i64)
    }

    pub async fn warns_prune(
        pool: &PgPool,
        chat_id: i64,
        user_id: i64,
        expiry_secs: i64,
    ) -> R<u64> {
        if expiry_secs <= 0 {
            return Ok(0);
        }
        let res = sqlx::query(
            "DELETE FROM warns_users WHERE chat_id = $1 AND user_id = $2 \
             AND updated_at < now() - make_interval(secs => $3)",
        )
        .bind(chat_id)
        .bind(user_id)
        .bind(expiry_secs as f64)
        .execute(pool)
        .await?;
        Ok(res.rows_affected())
    }

    pub async fn greeting_flag(pool: &PgPool, chat_id: i64, col: &str) -> R<bool> {
        let sql = match col {
            "auto_approve" => {
                "SELECT COALESCE(auto_approve,false) FROM greetings WHERE chat_id = $1"
            }
            "welcome_clean_old" => {
                "SELECT COALESCE(welcome_clean_old,false) FROM greetings WHERE chat_id = $1"
            }
            _ => "SELECT COALESCE(goodbye_clean_old,false) FROM greetings WHERE chat_id = $1",
        };
        let row: Option<(bool,)> = sqlx::query_as(sql)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map(|r| r.0).unwrap_or(false))
    }

    pub async fn greeting_last_msg(pool: &PgPool, chat_id: i64, kind: &str) -> R<Option<i64>> {
        let sql = if kind == "welcome" {
            "SELECT welcome_last_msg_id FROM greetings WHERE chat_id = $1"
        } else {
            "SELECT goodbye_last_msg_id FROM greetings WHERE chat_id = $1"
        };
        let row: Option<(Option<i64>,)> = sqlx::query_as(sql)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.and_then(|r| r.0))
    }

    pub async fn greeting_set_last_msg(pool: &PgPool, chat_id: i64, kind: &str, mid: i64) -> R<()> {
        let sql = if kind == "welcome" {
            "INSERT INTO greetings (chat_id, welcome_last_msg_id, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET welcome_last_msg_id = EXCLUDED.welcome_last_msg_id"
        } else {
            "INSERT INTO greetings (chat_id, goodbye_last_msg_id, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET goodbye_last_msg_id = EXCLUDED.goodbye_last_msg_id"
        };
        sqlx::query(sql)
            .bind(chat_id)
            .bind(mid)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn ephemeral_enabled(pool: &PgPool, chat_id: i64) -> R<bool> {
        let row: Option<(bool,)> = sqlx::query_as(
            "SELECT COALESCE(enabled,false) FROM ephemeral_settings WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(row.map(|r| r.0).unwrap_or(false))
    }

    pub async fn probation_duration(pool: &PgPool, chat_id: i64) -> R<Option<i64>> {
        let row: Option<(Option<i32>,)> = sqlx::query_as(
            "SELECT duration_seconds FROM probation_settings WHERE chat_id = $1 AND COALESCE(enabled,false) = true",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(row.and_then(|r| r.0).map(|d| d as i64).filter(|d| *d > 0))
    }

    pub async fn pin_flags(pool: &PgPool, chat_id: i64) -> R<(bool, bool)> {
        let row: Option<(Option<bool>, Option<bool>)> = sqlx::query_as(
            "SELECT anti_channel_pin, clean_linked FROM pins WHERE chat_id = $1 AND msg_id = 0 LIMIT 1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(match row {
            Some((a, c)) => (a.unwrap_or(false), c.unwrap_or(false)),
            None => (false, false),
        })
    }

    pub async fn tell_add(
        pool: &PgPool,
        chat_id: i64,
        from_id: i64,
        to_user_id: i64,
        text: &str,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO tells (chat_id, from_id, to_user_id, text) VALUES ($1, $2, $3, $4)",
        )
        .bind(chat_id)
        .bind(from_id)
        .bind(to_user_id)
        .bind(text)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn tell_take(pool: &PgPool, chat_id: i64, to_user_id: i64) -> R<Vec<(String, i64)>> {
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "DELETE FROM tells WHERE chat_id = $1 AND to_user_id = $2 RETURNING text, from_id",
        )
        .bind(chat_id)
        .bind(to_user_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }
}

pub mod tasks_cfg {
    use super::*;

    pub async fn night_modes(pool: &PgPool) -> R<Vec<(i64, i32, i32, String)>> {
        type NightRow = (i64, Option<i32>, Option<i32>, Option<String>);
        let rows: Vec<NightRow> = sqlx::query_as(
            "SELECT chat_id, start_minute, end_minute, lock_types FROM night_mode_settings WHERE COALESCE(enabled,false) = true",
        )
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(c, s, e, t)| s.map(|s| (c, s, e.unwrap_or(0), t.unwrap_or_default())))
            .collect())
    }

    pub async fn digest_due(pool: &PgPool) -> R<Vec<(i64, String)>> {
        let rows: Vec<(i64, Option<String>)> = sqlx::query_as(
            "SELECT chat_id, destination FROM digest_settings WHERE COALESCE(enabled,false) = true AND (last_sent_at IS NULL OR last_sent_at < now() - interval '24 hours') LIMIT 20",
        )
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| (r.0, r.1.unwrap_or_default()))
            .collect())
    }

    pub async fn digest_mark(pool: &PgPool, chat_id: i64) -> R<()> {
        sqlx::query("UPDATE digest_settings SET last_sent_at = now(), updated_at = now() WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn recurring_due(pool: &PgPool) -> R<Vec<(i64, i64, String, i64)>> {
        type RecurringRow = (i64, i64, Option<String>, i64);
        let rows: Vec<RecurringRow> = sqlx::query_as(
            "SELECT id, chat_id, text, interval_seconds FROM recurring_messages WHERE COALESCE(enabled,false) = true AND (next_run_at IS NULL OR next_run_at <= now()) LIMIT 20",
        )
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| (r.0, r.1, r.2.unwrap_or_default(), r.3))
            .collect())
    }

    pub async fn recurring_mark(
        pool: &PgPool,
        id: i64,
        msg_id: i64,
        interval_seconds: i64,
    ) -> R<()> {
        sqlx::query("UPDATE recurring_messages SET last_message_id = $2, next_run_at = now() + make_interval(secs => $3), updated_at = now() WHERE id = $1")
            .bind(id)
            .bind(msg_id)
            .bind(interval_seconds as f64)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn recurring_list(pool: &PgPool, chat_id: i64) -> R<Vec<(i64, i64, String)>> {
        let rows = sqlx::query_as::<_, (i64, i64, String)>(
            "SELECT id, interval_seconds::bigint, text FROM recurring_messages WHERE chat_id = $1 AND COALESCE(enabled, true) ORDER BY id DESC LIMIT 20",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn recurring_delete(pool: &PgPool, chat_id: i64, id: i64) -> R<bool> {
        let r = sqlx::query("DELETE FROM recurring_messages WHERE id = $1 AND chat_id = $2")
            .bind(id)
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(r.rows_affected() > 0)
    }

    pub async fn recurring_add(
        pool: &PgPool,
        chat_id: i64,
        text: &str,
        secs: i64,
        by: i64,
    ) -> R<()> {
        sqlx::query("INSERT INTO recurring_messages (chat_id, text, interval_seconds, next_run_at, enabled, created_by, created_at, updated_at) VALUES ($1, $2, $3, now() + make_interval(secs => $3), true, $4, now(), now())")
            .bind(chat_id)
            .bind(text)
            .bind(secs as f64)
            .bind(by)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn anon_toggle(pool: &PgPool, chat_id: i64) -> R<bool> {
        let row: Option<(Option<bool>,)> = sqlx::query_as(
            "UPDATE admin SET anon_admin = NOT COALESCE(anon_admin,false), updated_at = now() WHERE chat_id = $1 RETURNING anon_admin",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        if let Some((v,)) = row {
            return Ok(v.unwrap_or(false));
        }
        sqlx::query(
            "INSERT INTO admin (chat_id, anon_admin, created_at, updated_at) VALUES ($1, true, now(), now())",
        )
        .bind(chat_id)
        .execute(pool)
        .await?;
        Ok(true)
    }

    pub async fn anon_get(pool: &PgPool, chat_id: i64) -> R<bool> {
        let row: Option<(Option<bool>,)> =
            sqlx::query_as("SELECT anon_admin FROM admin WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0).unwrap_or(false))
    }

    pub async fn import_fbans(pool: &PgPool, dst: &str, src: &str) -> R<u64> {
        let res = sqlx::query(
            "INSERT INTO federation_bans (fed_id, user_id, reason, banned_by, created_at, updated_at) \
             SELECT $1, user_id, reason, banned_by, now(), now() FROM federation_bans WHERE fed_id = $2 \
             ON CONFLICT DO NOTHING",
        )
        .bind(dst)
        .bind(src)
        .execute(pool)
        .await?;
        Ok(res.rows_affected())
    }

    pub async fn zombies(pool: &PgPool, _chat_id: i64) -> R<Vec<(i64, Option<String>)>> {
        let rows: Vec<(i64, Option<String>)> = sqlx::query_as(
            "SELECT user_id, name FROM users WHERE last_activity IS NULL OR last_activity < now() - interval '30 days' ORDER BY last_activity NULLS FIRST LIMIT 20",
        )
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn reset_chat(pool: &PgPool, chat_id: i64) -> R<()> {
        for sql in [
            "DELETE FROM disable WHERE chat_id = $1",
            "DELETE FROM locks WHERE chat_id = $1",
            "DELETE FROM blacklists WHERE chat_id = $1",
            "DELETE FROM filters WHERE chat_id = $1",
            "DELETE FROM notes WHERE chat_id = $1",
            "DELETE FROM rules WHERE chat_id = $1",
            "DELETE FROM greetings WHERE chat_id = $1",
            "DELETE FROM antiflood_settings WHERE chat_id = $1",
            "DELETE FROM captcha_settings WHERE chat_id = $1",
        ] {
            let _ = sqlx::query(sql).bind(chat_id).execute(pool).await;
        }
        Ok(())
    }
}
