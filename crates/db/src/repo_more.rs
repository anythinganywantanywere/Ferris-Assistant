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
        pub media_limit: Option<i64>,
    }

    pub async fn get(pool: &PgPool, chat_id: i64) -> R<Option<Antiflood>> {
        Ok(sqlx::query_as::<_, Antiflood>(
            "SELECT chat_id, flood_limit, action, flood_action_time, media_limit \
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

    /// Separate limit for media messages (0 = fall back to the text limit).
    pub async fn set_media_limit(pool: &PgPool, chat_id: i64, limit: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO antiflood_settings (chat_id, media_limit, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET media_limit = EXCLUDED.media_limit, updated_at = now()",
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
        pub welcome_file_id: Option<String>,
        pub welcome_type: Option<i64>,
        pub welcome_btns: Option<serde_json::Value>,
        pub goodbye_file_id: Option<String>,
        pub goodbye_type: Option<i64>,
        pub goodbye_btns: Option<serde_json::Value>,
    }

    pub async fn get(pool: &PgPool, chat_id: i64) -> R<Option<Greeting>> {
        Ok(sqlx::query_as::<_, Greeting>(
            "SELECT chat_id, welcome_enabled, welcome_text, goodbye_enabled, goodbye_text, \
             welcome_file_id, welcome_type, welcome_btns, goodbye_file_id, goodbye_type, goodbye_btns \
             FROM greetings WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?)
    }

    /// Store a media greeting: `kind` is `welcome` or `goodbye`, `media_type`
    /// is `photo`, `video`, `document` or `animation`.
    pub async fn set_media(
        pool: &PgPool,
        chat_id: i64,
        kind: &str,
        file_id: &str,
        media_type: &str,
    ) -> R<()> {
        let sql = if kind == "welcome" {
            "INSERT INTO greetings (chat_id, welcome_enabled, goodbye_enabled, welcome_file_id, welcome_type, created_at, updated_at) \
             VALUES ($1, true, false, $2, $3, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET welcome_enabled = true, \
               welcome_file_id = EXCLUDED.welcome_file_id, welcome_type = EXCLUDED.welcome_type, \
               updated_at = now()"
        } else {
            "INSERT INTO greetings (chat_id, welcome_enabled, goodbye_enabled, goodbye_file_id, goodbye_type, created_at, updated_at) \
             VALUES ($1, false, true, $2, $3, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET goodbye_enabled = true, \
               goodbye_file_id = EXCLUDED.goodbye_file_id, goodbye_type = EXCLUDED.goodbye_type, \
               updated_at = now()"
        };
        let type_id: i64 = match media_type {
            "photo" => 1,
            "video" => 2,
            "animation" => 3,
            _ => 4,
        };
        sqlx::query(sql)
            .bind(chat_id)
            .bind(file_id)
            .bind(type_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn clear_media(pool: &PgPool, chat_id: i64, kind: &str) -> R<()> {
        let sql = if kind == "welcome" {
            "UPDATE greetings SET welcome_file_id = NULL, welcome_type = NULL, updated_at = now() WHERE chat_id = $1"
        } else {
            "UPDATE greetings SET goodbye_file_id = NULL, goodbye_type = NULL, updated_at = now() WHERE chat_id = $1"
        };
        sqlx::query(sql).bind(chat_id).execute(pool).await?;
        Ok(())
    }

    /// Replace the inline keyboard of a greeting (`welcome` / `goodbye`).
    pub async fn set_buttons(
        pool: &PgPool,
        chat_id: i64,
        kind: &str,
        buttons: &serde_json::Value,
    ) -> R<()> {
        let sql = if kind == "welcome" {
            "INSERT INTO greetings (chat_id, welcome_btns, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET welcome_btns = EXCLUDED.welcome_btns, \
               updated_at = now()"
        } else {
            "INSERT INTO greetings (chat_id, goodbye_btns, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET goodbye_btns = EXCLUDED.goodbye_btns, \
               updated_at = now()"
        };
        sqlx::query(sql)
            .bind(chat_id)
            .bind(buttons)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn set_welcome(pool: &PgPool, chat_id: i64, text: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO greetings (chat_id, welcome_enabled, goodbye_enabled, welcome_text, created_at, updated_at) \
             VALUES ($1, true, false, $2, now(), now()) \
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

    /// Auto-delete delay for a greeting (`welcome` / `goodbye`), 0 = keep.
    pub async fn delete_after(pool: &PgPool, chat_id: i64, kind: &str) -> R<i32> {
        let sql = if kind == "welcome" {
            "SELECT welcome_delete_after FROM greetings WHERE chat_id = $1"
        } else {
            "SELECT goodbye_delete_after FROM greetings WHERE chat_id = $1"
        };
        let row: Option<(i32,)> = sqlx::query_as(sql)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map(|r| r.0).unwrap_or(0))
    }

    pub async fn set_delete_after(pool: &PgPool, chat_id: i64, kind: &str, secs: i32) -> R<()> {
        let sql = if kind == "welcome" {
            "INSERT INTO greetings (chat_id, welcome_delete_after, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET welcome_delete_after = EXCLUDED.welcome_delete_after, \
               updated_at = now()"
        } else {
            "INSERT INTO greetings (chat_id, goodbye_delete_after, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET goodbye_delete_after = EXCLUDED.goodbye_delete_after, \
               updated_at = now()"
        };
        sqlx::query(sql)
            .bind(chat_id)
            .bind(secs.clamp(0, 86_400))
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn set_goodbye(pool: &PgPool, chat_id: i64, text: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO greetings (chat_id, welcome_enabled, goodbye_enabled, goodbye_text, created_at, updated_at) \
             VALUES ($1, false, true, $2, now(), now()) \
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

    /// Channel where federation actions are mirrored (0/NULL = none).
    pub async fn fed_log_chat(pool: &PgPool, fed_id: &str) -> R<Option<i64>> {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT log_chat_id FROM federations WHERE fed_id = $1")
                .bind(fed_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0).filter(|id| *id != 0))
    }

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

    /// (chat_id, reported_user_id, status) for one report.
    pub async fn get(pool: &PgPool, id: i64) -> R<Option<(i64, i64, String)>> {
        let row: Option<(i64, i64, Option<String>)> =
            sqlx::query_as("SELECT chat_id, reported_user_id, status FROM reports WHERE id = $1")
                .bind(id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|(c, u, s)| (c, u, s.unwrap_or_default())))
    }

    pub async fn set_status(pool: &PgPool, id: i64, status: &str) -> R<bool> {
        let res = sqlx::query("UPDATE reports SET status = $2, updated_at = now() WHERE id = $1")
            .bind(id)
            .bind(status)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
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

    /// When true, join requests are only auto-approved for approved users.
    pub async fn get_join_requests(pool: &PgPool, chat_id: i64) -> R<bool> {
        let row: Option<(bool,)> =
            sqlx::query_as("SELECT join_requests FROM captcha_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0).unwrap_or(false))
    }

    pub async fn set_join_requests(pool: &PgPool, chat_id: i64, on: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO captcha_settings (chat_id, join_requests, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET join_requests = EXCLUDED.join_requests, updated_at = now()",
        )
        .bind(chat_id)
        .bind(on)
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
            "SELECT COALESCE(SUM(messages),0)::bigint, COALESCE(SUM(joins),0)::bigint, COALESCE(SUM(leaves),0)::bigint FROM chat_daily_stats WHERE chat_id = $1 AND day = to_char(CURRENT_DATE,'YYYY-MM-DD')",
        )
        .bind(chat_id)
        .fetch_one(pool)
        .await?;
        Ok(row)
    }

    pub async fn chat_messages_total(pool: &PgPool, chat_id: i64) -> R<i64> {
        let row = sqlx::query_as::<_, (i64,)>(
            "SELECT COALESCE(SUM(messages),0)::bigint FROM chat_daily_stats WHERE chat_id = $1",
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

    /// Read the `enabled` flag of one of the known settings tables.
    pub async fn enabled_state(pool: &PgPool, table: &str, chat_id: i64) -> R<bool> {
        let sql = match table {
            "digest_settings" => {
                "SELECT COALESCE(enabled,false) FROM digest_settings WHERE chat_id = $1"
            }
            "night_mode_settings" => {
                "SELECT COALESCE(enabled,false) FROM night_mode_settings WHERE chat_id = $1"
            }
            "probation_settings" => {
                "SELECT COALESCE(enabled,false) FROM probation_settings WHERE chat_id = $1"
            }
            "ai_spam_settings" => {
                "SELECT COALESCE(enabled,false) FROM ai_spam_settings WHERE chat_id = $1"
            }
            "spam_db_settings" => {
                "SELECT COALESCE(enabled,false) FROM spam_db_settings WHERE chat_id = $1"
            }
            "spam_filter_settings" => {
                "SELECT COALESCE(mode,'off') <> 'off' FROM spam_filter_settings WHERE chat_id = $1"
            }
            "ephemeral_settings" => {
                "SELECT COALESCE(enabled,false) FROM ephemeral_settings WHERE chat_id = $1"
            }
            _ => return Ok(false),
        };
        let row: Option<(bool,)> = sqlx::query_as(sql)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map(|r| r.0).unwrap_or(false))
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

    /// Toggle one log category (`settings`, `admin`, `user`, `automated`,
    /// `reports`, `other`, `warns`). Returns the new value, or `None` when the
    /// chat has no log channel configured.
    pub async fn log_category_toggle(pool: &PgPool, chat_id: i64, cat: &str) -> R<Option<bool>> {
        let sql = match cat {
            "settings" => {
                "UPDATE log_channels SET cat_settings = NOT cat_settings, updated_at = now() \
                 WHERE chat_id = $1 RETURNING cat_settings"
            }
            "admin" => {
                "UPDATE log_channels SET cat_admin = NOT cat_admin, updated_at = now() \
                 WHERE chat_id = $1 RETURNING cat_admin"
            }
            "user" => {
                "UPDATE log_channels SET cat_user = NOT cat_user, updated_at = now() \
                 WHERE chat_id = $1 RETURNING cat_user"
            }
            "automated" => {
                "UPDATE log_channels SET cat_automated = NOT cat_automated, updated_at = now() \
                 WHERE chat_id = $1 RETURNING cat_automated"
            }
            "reports" => {
                "UPDATE log_channels SET cat_reports = NOT cat_reports, updated_at = now() \
                 WHERE chat_id = $1 RETURNING cat_reports"
            }
            "other" => {
                "UPDATE log_channels SET cat_other = NOT cat_other, updated_at = now() \
                 WHERE chat_id = $1 RETURNING cat_other"
            }
            "warns" => {
                "UPDATE log_channels SET cat_warns = NOT cat_warns, updated_at = now() \
                 WHERE chat_id = $1 RETURNING cat_warns"
            }
            _ => return Ok(None),
        };
        let row: Option<(bool,)> = sqlx::query_as(sql)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map(|r| r.0))
    }

    /// Whether a log category is enabled. Defaults to true when the chat has
    /// no log channel row (nothing to filter).
    pub async fn log_category_on(pool: &PgPool, chat_id: i64, cat: &str) -> R<bool> {
        let sql = match cat {
            "settings" => "SELECT cat_settings FROM log_channels WHERE chat_id = $1",
            "admin" => "SELECT cat_admin FROM log_channels WHERE chat_id = $1",
            "user" => "SELECT cat_user FROM log_channels WHERE chat_id = $1",
            "automated" => "SELECT cat_automated FROM log_channels WHERE chat_id = $1",
            "reports" => "SELECT cat_reports FROM log_channels WHERE chat_id = $1",
            "other" => "SELECT cat_other FROM log_channels WHERE chat_id = $1",
            "warns" => "SELECT cat_warns FROM log_channels WHERE chat_id = $1",
            _ => return Ok(false),
        };
        let row: Option<(bool,)> = sqlx::query_as(sql)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map(|r| r.0).unwrap_or(true))
    }

    /// Set one log category explicitly (used by `/import`).
    pub async fn log_category_set(pool: &PgPool, chat_id: i64, cat: &str, on: bool) -> R<()> {
        let sql = match cat {
            "settings" => {
                "UPDATE log_channels SET cat_settings = $2, updated_at = now() WHERE chat_id = $1"
            }
            "admin" => {
                "UPDATE log_channels SET cat_admin = $2, updated_at = now() WHERE chat_id = $1"
            }
            "user" => {
                "UPDATE log_channels SET cat_user = $2, updated_at = now() WHERE chat_id = $1"
            }
            "automated" => {
                "UPDATE log_channels SET cat_automated = $2, updated_at = now() WHERE chat_id = $1"
            }
            "reports" => {
                "UPDATE log_channels SET cat_reports = $2, updated_at = now() WHERE chat_id = $1"
            }
            "other" => {
                "UPDATE log_channels SET cat_other = $2, updated_at = now() WHERE chat_id = $1"
            }
            "warns" => {
                "UPDATE log_channels SET cat_warns = $2, updated_at = now() WHERE chat_id = $1"
            }
            _ => return Ok(()),
        };
        sqlx::query(sql)
            .bind(chat_id)
            .bind(on)
            .execute(pool)
            .await?;
        Ok(())
    }

    /// Whether `user_id` is on the chat's approved list.
    pub async fn is_approved(pool: &PgPool, chat_id: i64, user_id: i64) -> R<bool> {
        let row: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM approved_users WHERE chat_id = $1 AND user_id = $2)",
        )
        .bind(chat_id)
        .bind(user_id)
        .fetch_one(pool)
        .await?;
        Ok(row.0)
    }

    /// (enabled, destination) for the daily digest.
    pub async fn digest_get(pool: &PgPool, chat_id: i64) -> R<(bool, String)> {
        let row: Option<(bool, String)> =
            sqlx::query_as("SELECT enabled, destination FROM digest_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.unwrap_or((false, String::new())))
    }

    /// Update the digest switch and/or destination (`''`, `group` or `log`).
    pub async fn digest_set(
        pool: &PgPool,
        chat_id: i64,
        enabled: Option<bool>,
        destination: Option<&str>,
    ) -> R<()> {
        if let Some(dest) = destination {
            sqlx::query(
                "INSERT INTO digest_settings (chat_id, destination, updated_at) VALUES ($1, $2, now()) \
                 ON CONFLICT (chat_id) DO UPDATE SET destination = EXCLUDED.destination, updated_at = now()",
            )
            .bind(chat_id)
            .bind(dest)
            .execute(pool)
            .await?;
        }
        if let Some(on) = enabled {
            sqlx::query(
                "INSERT INTO digest_settings (chat_id, enabled, updated_at) VALUES ($1, $2, now()) \
                 ON CONFLICT (chat_id) DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = now()",
            )
            .bind(chat_id)
            .bind(on)
            .execute(pool)
            .await?;
        }
        Ok(())
    }

    /// (enabled, duration_seconds) for probation.
    pub async fn probation_get(pool: &PgPool, chat_id: i64) -> R<(bool, i32)> {
        let row: Option<(bool, i32)> = sqlx::query_as(
            "SELECT enabled, duration_seconds FROM probation_settings WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(row.unwrap_or((false, 86_400)))
    }

    pub async fn probation_set(pool: &PgPool, chat_id: i64, enabled: bool, duration: i32) -> R<()> {
        sqlx::query(
            "INSERT INTO probation_settings (chat_id, enabled, duration_seconds) VALUES ($1, $2, $3) \
             ON CONFLICT (chat_id) DO UPDATE SET enabled = EXCLUDED.enabled, \
               duration_seconds = EXCLUDED.duration_seconds",
        )
        .bind(chat_id)
        .bind(enabled)
        .bind(duration)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn ephemeral_set(pool: &PgPool, chat_id: i64, on: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO ephemeral_settings (chat_id, enabled) VALUES ($1, $2) \
             ON CONFLICT (chat_id) DO UPDATE SET enabled = EXCLUDED.enabled",
        )
        .bind(chat_id)
        .bind(on)
        .execute(pool)
        .await?;
        Ok(())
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

    pub async fn fed_log_chat(pool: &PgPool, fed_id: &str) -> R<Option<i64>> {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT log_chat_id FROM federations WHERE fed_id = $1")
                .bind(fed_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0).filter(|id| *id != 0))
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

    /// Set the spam-filter mode (`off`, `on`, `dryrun`) and threshold.
    pub async fn set_filter(pool: &PgPool, chat_id: i64, mode: &str, threshold: f64) -> R<()> {
        sqlx::query(
            "INSERT INTO spam_filter_settings (chat_id, mode, threshold, updated_at) \
             VALUES ($1, $2, $3, now()) \
             ON CONFLICT (chat_id) DO UPDATE SET mode = EXCLUDED.mode, \
               threshold = EXCLUDED.threshold, updated_at = now()",
        )
        .bind(chat_id)
        .bind(mode)
        .bind(threshold)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Spam-database switches: enabled, action (`ban`/`mute`), cas, lols, shared.
    pub async fn spamdb_set(
        pool: &PgPool,
        chat_id: i64,
        enabled: bool,
        action: &str,
        cas: bool,
        lols: bool,
        shared: bool,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO spam_db_settings (chat_id, enabled, action, check_cas, check_lols, check_shared) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (chat_id) DO UPDATE SET enabled = EXCLUDED.enabled, \
               action = EXCLUDED.action, check_cas = EXCLUDED.check_cas, \
               check_lols = EXCLUDED.check_lols, check_shared = EXCLUDED.check_shared",
        )
        .bind(chat_id)
        .bind(enabled)
        .bind(action)
        .bind(cas)
        .bind(lols)
        .bind(shared || !(cas || lols || shared))
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn ai_set(pool: &PgPool, chat_id: i64, enabled: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO ai_spam_settings (chat_id, enabled) VALUES ($1, $2) \
             ON CONFLICT (chat_id) DO UPDATE SET enabled = EXCLUDED.enabled",
        )
        .bind(chat_id)
        .bind(enabled)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Newest sample with its ids, for `/spamsamples list`.
    pub async fn samples_list(
        pool: &PgPool,
        chat_id: i64,
        limit: i64,
    ) -> R<Vec<(i64, String, String)>> {
        let rows: Vec<(i64, String, String)> = sqlx::query_as(
            "SELECT id, label, text FROM spam_samples WHERE chat_id = $1 ORDER BY id DESC LIMIT $2",
        )
        .bind(chat_id)
        .bind(limit.clamp(1, 100))
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn sample_delete(pool: &PgPool, chat_id: i64, id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM spam_samples WHERE chat_id = $1 AND id = $2")
            .bind(chat_id)
            .bind(id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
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
            "DELETE FROM blacklist_settings WHERE chat_id = $1",
            "DELETE FROM sticker_bl WHERE chat_id = $1",
            "DELETE FROM sticker_bl_settings WHERE chat_id = $1",
            "DELETE FROM automod_settings WHERE chat_id = $1",
            "DELETE FROM automod_exempt WHERE chat_id = $1",
            "DELETE FROM spam_filter_settings WHERE chat_id = $1",
            "DELETE FROM spam_db_settings WHERE chat_id = $1",
            "DELETE FROM ai_spam_settings WHERE chat_id = $1",
            "DELETE FROM spam_samples WHERE chat_id = $1",
            "DELETE FROM spam_alerts WHERE chat_id = $1",
            "DELETE FROM night_mode_settings WHERE chat_id = $1",
            "DELETE FROM digest_settings WHERE chat_id = $1",
            "DELETE FROM probation_settings WHERE chat_id = $1",
            "DELETE FROM ephemeral_settings WHERE chat_id = $1",
            "DELETE FROM cleaner_settings WHERE chat_id = $1",
            "DELETE FROM warns_settings WHERE chat_id = $1",
            "DELETE FROM warns_users WHERE chat_id = $1",
            "DELETE FROM chat_daily_stats WHERE chat_id = $1",
            "DELETE FROM chat_hourly_stats WHERE chat_id = $1",
            "DELETE FROM chat_member_daily_stats WHERE chat_id = $1",
            "DELETE FROM chat_command_daily WHERE chat_id = $1",
            "DELETE FROM chat_join_log WHERE chat_id = $1",
            "DELETE FROM chat_members WHERE chat_id = $1",
            "DELETE FROM permapins WHERE chat_id = $1",
            "DELETE FROM backup_settings WHERE chat_id = $1",
        ] {
            let _ = sqlx::query(sql).bind(chat_id).execute(pool).await;
        }
        Ok(())
    }
}

/// Pending antispam review entries backing the "Not spam" button.
pub mod spam_alerts {
    use super::*;

    /// Remember a removed message so an admin can still label it as ham.
    /// Returns the alert row id used in the callback data.
    #[allow(clippy::too_many_arguments)]
    pub async fn add(
        pool: &PgPool,
        chat_id: i64,
        alert_chat_id: i64,
        alert_msg_id: i64,
        text: &str,
        normalized: &str,
        sender_id: i64,
        reason: &str,
    ) -> R<i64> {
        let row: (i64,) = sqlx::query_as(
            "INSERT INTO spam_alerts \
             (chat_id, alert_chat_id, alert_msg_id, text, normalized, sender_id, reason) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        )
        .bind(chat_id)
        .bind(alert_chat_id)
        .bind(alert_msg_id)
        .bind(text)
        .bind(normalized)
        .bind(sender_id)
        .bind(reason)
        .fetch_one(pool)
        .await?;
        Ok(row.0)
    }

    /// (chat_id, text, normalized, sender_id) for one alert.
    pub async fn get(pool: &PgPool, id: i64) -> R<Option<(i64, String, String, i64)>> {
        Ok(sqlx::query_as(
            "SELECT chat_id, text, normalized, sender_id FROM spam_alerts WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?)
    }

    pub async fn delete(pool: &PgPool, id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM spam_alerts WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    /// Attach the id of the alert message that carries the review buttons.
    pub async fn set_msg_id(pool: &PgPool, id: i64, msg_id: i64) -> R<()> {
        sqlx::query("UPDATE spam_alerts SET alert_msg_id = $2 WHERE id = $1")
            .bind(id)
            .bind(msg_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    /// Newest pending alert id for a chat.
    pub async fn latest(pool: &PgPool, chat_id: i64) -> R<Option<i64>> {
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT id FROM spam_alerts WHERE chat_id = $1 ORDER BY id DESC LIMIT 1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(row.map(|r| r.0))
    }

    pub async fn clear(pool: &PgPool, chat_id: i64) -> R<u64> {
        let res = sqlx::query("DELETE FROM spam_alerts WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected())
    }

    /// Drop review entries older than `days` (called from the scheduler).
    pub async fn purge(pool: &PgPool, days: i32) -> R<u64> {
        let res = sqlx::query(
            "DELETE FROM spam_alerts WHERE created_at < now() - make_interval(days => $1)",
        )
        .bind(days.max(1))
        .execute(pool)
        .await?;
        Ok(res.rows_affected())
    }
}

/// Auto-moderation: block links / forwards, optionally only for new members.
pub mod automod {
    use super::*;
    use sqlx::FromRow;

    #[derive(Debug, Clone, FromRow)]
    pub struct AutoMod {
        pub chat_id: i64,
        pub enabled: bool,
        pub block_links: bool,
        pub block_forwards: bool,
        pub new_members_only: bool,
        pub new_member_days: i32,
        pub domain_allowlist: Vec<String>,
    }

    pub async fn get(pool: &PgPool, chat_id: i64) -> R<Option<AutoMod>> {
        Ok(sqlx::query_as::<_, AutoMod>(
            "SELECT chat_id, enabled, block_links, block_forwards, new_members_only, \
             new_member_days, domain_allowlist FROM automod_settings WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?)
    }

    pub async fn ensure(pool: &PgPool, chat_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO automod_settings (chat_id) VALUES ($1) ON CONFLICT (chat_id) DO NOTHING",
        )
        .bind(chat_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Toggle one boolean switch: `enabled`, `block_links`, `block_forwards`,
    /// `new_members_only`. Returns the new value.
    pub async fn toggle(pool: &PgPool, chat_id: i64, field: &str) -> R<bool> {
        ensure(pool, chat_id).await?;
        let sql = match field {
            "enabled" => {
                "UPDATE automod_settings SET enabled = NOT enabled, updated_at = now() \
                 WHERE chat_id = $1 RETURNING enabled"
            }
            "block_links" => {
                "UPDATE automod_settings SET block_links = NOT block_links, updated_at = now() \
                 WHERE chat_id = $1 RETURNING block_links"
            }
            "block_forwards" => {
                "UPDATE automod_settings SET block_forwards = NOT block_forwards, updated_at = now() \
                 WHERE chat_id = $1 RETURNING block_forwards"
            }
            _ => {
                "UPDATE automod_settings SET new_members_only = NOT new_members_only, updated_at = now() \
                 WHERE chat_id = $1 RETURNING new_members_only"
            }
        };
        let row: (bool,) = sqlx::query_as(sql).bind(chat_id).fetch_one(pool).await?;
        Ok(row.0)
    }

    /// Set one boolean switch explicitly.
    pub async fn set(pool: &PgPool, chat_id: i64, field: &str, value: bool) -> R<()> {
        ensure(pool, chat_id).await?;
        let sql = match field {
            "enabled" => {
                "UPDATE automod_settings SET enabled = $2, updated_at = now() WHERE chat_id = $1"
            }
            "block_links" => {
                "UPDATE automod_settings SET block_links = $2, updated_at = now() WHERE chat_id = $1"
            }
            "block_forwards" => {
                "UPDATE automod_settings SET block_forwards = $2, updated_at = now() WHERE chat_id = $1"
            }
            _ => {
                "UPDATE automod_settings SET new_members_only = $2, updated_at = now() WHERE chat_id = $1"
            }
        };
        sqlx::query(sql)
            .bind(chat_id)
            .bind(value)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn set_days(pool: &PgPool, chat_id: i64, days: i32) -> R<()> {
        ensure(pool, chat_id).await?;
        sqlx::query(
            "UPDATE automod_settings SET new_member_days = $2, updated_at = now() WHERE chat_id = $1",
        )
        .bind(chat_id)
        .bind(days.clamp(0, 365))
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Add a domain to the allowlist (lowercased, deduplicated).
    pub async fn allow_add(pool: &PgPool, chat_id: i64, domain: &str) -> R<()> {
        ensure(pool, chat_id).await?;
        sqlx::query(
            "UPDATE automod_settings SET domain_allowlist = \
             ARRAY(SELECT DISTINCT d FROM unnest(domain_allowlist || $2::text) AS d ORDER BY d), \
             updated_at = now() WHERE chat_id = $1",
        )
        .bind(chat_id)
        .bind(domain)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn allow_remove(pool: &PgPool, chat_id: i64, domain: &str) -> R<bool> {
        let row: Option<(Vec<String>,)> = sqlx::query_as(
            "UPDATE automod_settings SET domain_allowlist = array_remove(domain_allowlist, $2), \
             updated_at = now() WHERE chat_id = $1 RETURNING domain_allowlist",
        )
        .bind(chat_id)
        .bind(domain)
        .fetch_optional(pool)
        .await?;
        Ok(row.is_some())
    }

    pub async fn allowlist(pool: &PgPool, chat_id: i64) -> R<Vec<String>> {
        let row: Option<(Vec<String>,)> =
            sqlx::query_as("SELECT domain_allowlist FROM automod_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0).unwrap_or_default())
    }

    /// Record a join (first time only).
    pub async fn join_record(pool: &PgPool, chat_id: i64, user_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO chat_join_log (chat_id, user_id) VALUES ($1, $2) \
             ON CONFLICT (chat_id, user_id) DO NOTHING",
        )
        .bind(chat_id)
        .bind(user_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// True when the member first joined less than `days` days ago.
    pub async fn is_new_member(pool: &PgPool, chat_id: i64, user_id: i64, days: i32) -> R<bool> {
        let row: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM chat_join_log WHERE chat_id = $1 AND user_id = $2 \
             AND joined_at > now() - make_interval(days => $3))",
        )
        .bind(chat_id)
        .bind(user_id)
        .bind(days.max(0))
        .fetch_one(pool)
        .await?;
        Ok(row.0)
    }

    /// Users that auto-mod never touches in this chat.
    pub async fn exempt_add(pool: &PgPool, chat_id: i64, user_id: i64, by: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO automod_exempt (chat_id, user_id, added_by) VALUES ($1, $2, $3) \
             ON CONFLICT (chat_id, user_id) DO NOTHING",
        )
        .bind(chat_id)
        .bind(user_id)
        .bind(by)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn exempt_remove(pool: &PgPool, chat_id: i64, user_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM automod_exempt WHERE chat_id = $1 AND user_id = $2")
            .bind(chat_id)
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn exempt_list(pool: &PgPool, chat_id: i64) -> R<Vec<i64>> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT user_id FROM automod_exempt WHERE chat_id = $1 ORDER BY user_id",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    pub async fn is_exempt(pool: &PgPool, chat_id: i64, user_id: i64) -> R<bool> {
        let row: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM automod_exempt WHERE chat_id = $1 AND user_id = $2)",
        )
        .bind(chat_id)
        .bind(user_id)
        .fetch_one(pool)
        .await?;
        Ok(row.0)
    }

    /// Drop every join record for one chat (used by `/reset` and tests).
    pub async fn clear_join_log(pool: &PgPool, chat_id: i64) -> R<u64> {
        let res = sqlx::query("DELETE FROM chat_join_log WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected())
    }

    /// Drop join records older than `days` so the table cannot grow forever.
    pub async fn purge_join_log(pool: &PgPool, days: i32) -> R<u64> {
        let res = sqlx::query(
            "DELETE FROM chat_join_log WHERE joined_at < now() - make_interval(days => $1)",
        )
        .bind(days.max(1))
        .execute(pool)
        .await?;
        Ok(res.rows_affected())
    }
}

/// Federation ban lookup used when a member joins a chat.
pub mod fed_join {
    use super::*;

    /// (fed_id, reason) when the user is federation-banned in this chat's fed
    /// or in a federation this chat's fed subscribes to.
    pub async fn ban_for_user(
        pool: &PgPool,
        chat_id: i64,
        user_id: i64,
    ) -> R<Option<(String, String)>> {
        let row: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT b.fed_id, b.reason FROM federation_bans b \
             WHERE b.user_id = $2 AND b.fed_id IN ( \
               SELECT fed_id FROM federation_chats WHERE chat_id = $1 \
               UNION \
               SELECT s.subscribed_fed_id FROM federation_subs s \
                 JOIN federation_chats c ON c.fed_id = s.fed_id WHERE c.chat_id = $1 \
             ) LIMIT 1",
        )
        .bind(chat_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
        Ok(row.map(|(f, r)| (f, r.unwrap_or_default())))
    }
}

/// One-call toggles for the `/settings` panel.
pub mod settings_toggle {
    use super::*;

    /// Toggle a whitelisted boolean setting and return its new value.
    pub async fn toggle(pool: &PgPool, chat_id: i64, key: &str) -> R<Option<bool>> {
        let sql = match key {
            "welcome" => {
                "UPDATE greetings SET welcome_enabled = NOT COALESCE(welcome_enabled,false), \
                 updated_at = now() WHERE chat_id = $1 RETURNING welcome_enabled"
            }
            "goodbye" => {
                "UPDATE greetings SET goodbye_enabled = NOT COALESCE(goodbye_enabled,false), \
                 updated_at = now() WHERE chat_id = $1 RETURNING goodbye_enabled"
            }
            "autoapprove" => {
                "UPDATE greetings SET auto_approve = NOT COALESCE(auto_approve,false), \
                 updated_at = now() WHERE chat_id = $1 RETURNING auto_approve"
            }
            "cleanwelcome" => {
                "UPDATE greetings SET welcome_clean_old = NOT COALESCE(welcome_clean_old,false), \
                 updated_at = now() WHERE chat_id = $1 RETURNING welcome_clean_old"
            }
            "cleangoodbye" => {
                "UPDATE greetings SET goodbye_clean_old = NOT COALESCE(goodbye_clean_old,false), \
                 updated_at = now() WHERE chat_id = $1 RETURNING goodbye_clean_old"
            }
            "captcha" => {
                "UPDATE captcha_settings SET enabled = NOT COALESCE(enabled,false), \
                 updated_at = now() WHERE chat_id = $1 RETURNING enabled"
            }
            "cleanservice" => {
                "UPDATE cleaner_settings SET cleanservice = NOT cleanservice, \
                 updated_at = now() WHERE chat_id = $1 RETURNING cleanservice"
            }
            "cleanbluetext" => {
                "UPDATE cleaner_settings SET cleanbluetext = NOT cleanbluetext, \
                 updated_at = now() WHERE chat_id = $1 RETURNING cleanbluetext"
            }
            "antichannelpin" => {
                "UPDATE pins SET anti_channel_pin = NOT COALESCE(anti_channel_pin,false), \
                 updated_at = now() WHERE chat_id = $1 AND msg_id = 0 RETURNING anti_channel_pin"
            }
            "cleanlinked" => {
                "UPDATE pins SET clean_linked = NOT COALESCE(clean_linked,false), \
                 updated_at = now() WHERE chat_id = $1 AND msg_id = 0 RETURNING clean_linked"
            }
            "privaterules" => {
                "UPDATE rules SET private = NOT COALESCE(private,false), \
                 updated_at = now() WHERE chat_id = $1 RETURNING private"
            }
            _ => return Ok(None),
        };
        let row: Option<(Option<bool>,)> = sqlx::query_as(sql)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        if let Some((v,)) = row {
            return Ok(Some(v.unwrap_or(false)));
        }
        // No settings row yet: create it with the switch already on.
        let insert = match key {
            "welcome" => {
                "INSERT INTO greetings (chat_id, welcome_enabled, goodbye_enabled, created_at, updated_at) \
                 VALUES ($1, true, false, now(), now())"
            }
            "goodbye" => {
                "INSERT INTO greetings (chat_id, welcome_enabled, goodbye_enabled, created_at, updated_at) \
                 VALUES ($1, false, true, now(), now())"
            }
            "autoapprove" => {
                "INSERT INTO greetings (chat_id, welcome_enabled, goodbye_enabled, auto_approve, created_at, updated_at) \
                 VALUES ($1, false, false, true, now(), now())"
            }
            "cleanwelcome" => {
                "INSERT INTO greetings (chat_id, welcome_enabled, goodbye_enabled, welcome_clean_old, created_at, updated_at) \
                 VALUES ($1, false, false, true, now(), now())"
            }
            "cleangoodbye" => {
                "INSERT INTO greetings (chat_id, welcome_enabled, goodbye_enabled, goodbye_clean_old, created_at, updated_at) \
                 VALUES ($1, false, false, true, now(), now())"
            }
            "captcha" => "INSERT INTO captcha_settings (chat_id, enabled) VALUES ($1, true)",
            "cleanservice" => {
                "INSERT INTO cleaner_settings (chat_id, cleanservice) VALUES ($1, true)"
            }
            "cleanbluetext" => {
                "INSERT INTO cleaner_settings (chat_id, cleanbluetext) VALUES ($1, true)"
            }
            "antichannelpin" => {
                "INSERT INTO pins (chat_id, msg_id, anti_channel_pin, created_at, updated_at) \
                 VALUES ($1, 0, true, now(), now())"
            }
            "cleanlinked" => {
                "INSERT INTO pins (chat_id, msg_id, clean_linked, created_at, updated_at) \
                 VALUES ($1, 0, true, now(), now())"
            }
            "privaterules" => {
                "INSERT INTO rules (chat_id, private, created_at, updated_at) \
                 VALUES ($1, true, now(), now())"
            }
            _ => return Ok(None),
        };
        sqlx::query(insert).bind(chat_id).execute(pool).await?;
        Ok(Some(true))
    }

    /// Read a whitelisted boolean setting (false when unset).
    pub async fn read(pool: &PgPool, chat_id: i64, key: &str) -> R<bool> {
        let sql = match key {
            "welcome" => "SELECT COALESCE(welcome_enabled,false) FROM greetings WHERE chat_id = $1",
            "goodbye" => "SELECT COALESCE(goodbye_enabled,false) FROM greetings WHERE chat_id = $1",
            "autoapprove" => {
                "SELECT COALESCE(auto_approve,false) FROM greetings WHERE chat_id = $1"
            }
            "cleanwelcome" => {
                "SELECT COALESCE(welcome_clean_old,false) FROM greetings WHERE chat_id = $1"
            }
            "cleangoodbye" => {
                "SELECT COALESCE(goodbye_clean_old,false) FROM greetings WHERE chat_id = $1"
            }
            "captcha" => "SELECT COALESCE(enabled,false) FROM captcha_settings WHERE chat_id = $1",
            "cleanservice" => {
                "SELECT COALESCE(cleanservice,false) FROM cleaner_settings WHERE chat_id = $1"
            }
            "cleanbluetext" => {
                "SELECT COALESCE(cleanbluetext,false) FROM cleaner_settings WHERE chat_id = $1"
            }
            "antichannelpin" => {
                "SELECT COALESCE(anti_channel_pin,false) FROM pins WHERE chat_id = $1 AND msg_id = 0"
            }
            "cleanlinked" => {
                "SELECT COALESCE(clean_linked,false) FROM pins WHERE chat_id = $1 AND msg_id = 0"
            }
            "privaterules" => "SELECT COALESCE(private,false) FROM rules WHERE chat_id = $1",
            _ => return Ok(false),
        };
        let row: Option<(bool,)> = sqlx::query_as(sql)
            .bind(chat_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.map(|r| r.0).unwrap_or(false))
    }

    /// Every `/settings` switch in one round trip.
    pub async fn snapshot(pool: &PgPool, chat_id: i64) -> R<Snapshot> {
        let row: SnapshotRow = sqlx::query_as(
            "SELECT \
               COALESCE((SELECT welcome_enabled FROM greetings WHERE chat_id = $1), false) AS welcome, \
               COALESCE((SELECT goodbye_enabled FROM greetings WHERE chat_id = $1), false) AS goodbye, \
               COALESCE((SELECT auto_approve FROM greetings WHERE chat_id = $1), false) AS autoapprove, \
               COALESCE((SELECT welcome_clean_old FROM greetings WHERE chat_id = $1), false) AS cleanwelcome, \
               COALESCE((SELECT goodbye_clean_old FROM greetings WHERE chat_id = $1), false) AS cleangoodbye, \
               COALESCE((SELECT enabled FROM captcha_settings WHERE chat_id = $1), false) AS captcha, \
               COALESCE((SELECT cleanservice FROM cleaner_settings WHERE chat_id = $1), false) AS cleanservice, \
               COALESCE((SELECT cleanbluetext FROM cleaner_settings WHERE chat_id = $1), false) AS cleanbluetext, \
               COALESCE((SELECT anti_channel_pin FROM pins WHERE chat_id = $1 AND msg_id = 0), false) AS antichannelpin, \
               COALESCE((SELECT clean_linked FROM pins WHERE chat_id = $1 AND msg_id = 0), false) AS cleanlinked, \
               COALESCE((SELECT private FROM rules WHERE chat_id = $1), false) AS privaterules, \
               COALESCE((SELECT enabled FROM ephemeral_settings WHERE chat_id = $1), false) AS ephemeral, \
               COALESCE((SELECT enabled FROM night_mode_settings WHERE chat_id = $1), false) AS nightmode, \
               COALESCE((SELECT enabled FROM digest_settings WHERE chat_id = $1), false) AS digest, \
               COALESCE((SELECT enabled FROM probation_settings WHERE chat_id = $1), false) AS probation, \
               COALESCE((SELECT enabled FROM ai_spam_settings WHERE chat_id = $1), false) AS aispam, \
               COALESCE((SELECT enabled FROM spam_db_settings WHERE chat_id = $1), false) AS spamdb, \
               COALESCE((SELECT mode <> 'off' FROM spam_filter_settings WHERE chat_id = $1), false) AS spamfilter",
        )
        .bind(chat_id)
        .fetch_one(pool)
        .await?;
        Ok(Snapshot {
            welcome: row.welcome,
            goodbye: row.goodbye,
            autoapprove: row.autoapprove,
            cleanwelcome: row.cleanwelcome,
            cleangoodbye: row.cleangoodbye,
            captcha: row.captcha,
            cleanservice: row.cleanservice,
            cleanbluetext: row.cleanbluetext,
            antichannelpin: row.antichannelpin,
            cleanlinked: row.cleanlinked,
            privaterules: row.privaterules,
            ephemeral: row.ephemeral,
            nightmode: row.nightmode,
            digest: row.digest,
            probation: row.probation,
            aispam: row.aispam,
            spamdb: row.spamdb,
            spamfilter: row.spamfilter,
        })
    }
}

#[derive(sqlx::FromRow)]
struct SnapshotRow {
    welcome: bool,
    goodbye: bool,
    autoapprove: bool,
    cleanwelcome: bool,
    cleangoodbye: bool,
    captcha: bool,
    cleanservice: bool,
    cleanbluetext: bool,
    antichannelpin: bool,
    cleanlinked: bool,
    privaterules: bool,
    ephemeral: bool,
    nightmode: bool,
    digest: bool,
    probation: bool,
    aispam: bool,
    spamdb: bool,
    spamfilter: bool,
}

/// All `/settings` switches in one value.
#[derive(Debug, Clone, Copy, Default)]
pub struct Snapshot {
    pub welcome: bool,
    pub goodbye: bool,
    pub autoapprove: bool,
    pub cleanwelcome: bool,
    pub cleangoodbye: bool,
    pub captcha: bool,
    pub cleanservice: bool,
    pub cleanbluetext: bool,
    pub antichannelpin: bool,
    pub cleanlinked: bool,
    pub privaterules: bool,
    pub ephemeral: bool,
    pub nightmode: bool,
    pub digest: bool,
    pub probation: bool,
    pub aispam: bool,
    pub spamdb: bool,
    pub spamfilter: bool,
}

/// Per-chat message / join / leave counters written by the bot's batched
/// stats buffer and read by `/stats` and the daily digest.
pub mod chat_stats {
    use super::*;

    pub async fn bump_daily(
        pool: &PgPool,
        chat_id: i64,
        day: &str,
        messages: i64,
        joins: i64,
        leaves: i64,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO chat_daily_stats (chat_id, day, messages, joins, leaves) \
             VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (chat_id, day) DO UPDATE SET \
               messages = chat_daily_stats.messages + EXCLUDED.messages, \
               joins = chat_daily_stats.joins + EXCLUDED.joins, \
               leaves = chat_daily_stats.leaves + EXCLUDED.leaves",
        )
        .bind(chat_id)
        .bind(day)
        .bind(messages)
        .bind(joins)
        .bind(leaves)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn bump_hourly(
        pool: &PgPool,
        chat_id: i64,
        day: &str,
        hour: i16,
        messages: i64,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO chat_hourly_stats (chat_id, day, hour, messages) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (chat_id, day, hour) DO UPDATE SET \
               messages = chat_hourly_stats.messages + EXCLUDED.messages",
        )
        .bind(chat_id)
        .bind(day)
        .bind(hour)
        .bind(messages)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn bump_member(
        pool: &PgPool,
        chat_id: i64,
        day: &str,
        user_id: i64,
        messages: i64,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO chat_member_daily_stats (chat_id, day, user_id, messages) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (chat_id, day, user_id) DO UPDATE SET \
               messages = chat_member_daily_stats.messages + EXCLUDED.messages",
        )
        .bind(chat_id)
        .bind(day)
        .bind(user_id)
        .bind(messages)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn bump_command(
        pool: &PgPool,
        chat_id: i64,
        day: &str,
        command: &str,
        count: i64,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO chat_command_daily (chat_id, day, command, count) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (chat_id, day, command) DO UPDATE SET \
               count = chat_command_daily.count + EXCLUDED.count",
        )
        .bind(chat_id)
        .bind(day)
        .bind(command)
        .bind(count)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Drop every stored counter for a chat (used by `/reset` and tests).
    pub async fn clear(pool: &PgPool, chat_id: i64) -> R<()> {
        for sql in [
            "DELETE FROM chat_daily_stats WHERE chat_id = $1",
            "DELETE FROM chat_hourly_stats WHERE chat_id = $1",
            "DELETE FROM chat_member_daily_stats WHERE chat_id = $1",
            "DELETE FROM chat_command_daily WHERE chat_id = $1",
        ] {
            sqlx::query(sql).bind(chat_id).execute(pool).await?;
        }
        Ok(())
    }

    /// Busiest hour of the day so far: (hour, messages).
    pub async fn peak_hour(pool: &PgPool, chat_id: i64, day: &str) -> R<Option<(i16, i64)>> {
        let row: Option<(i16, i64)> = sqlx::query_as(
            "SELECT hour, messages FROM chat_hourly_stats WHERE chat_id = $1 AND day = $2 \
             ORDER BY messages DESC, hour LIMIT 1",
        )
        .bind(chat_id)
        .bind(day)
        .fetch_optional(pool)
        .await?;
        Ok(row)
    }

    /// Most active members of the day: (user_id, messages).
    pub async fn top_members(
        pool: &PgPool,
        chat_id: i64,
        day: &str,
        limit: i64,
    ) -> R<Vec<(i64, i64)>> {
        let rows: Vec<(i64, i64)> = sqlx::query_as(
            "SELECT user_id, messages FROM chat_member_daily_stats WHERE chat_id = $1 AND day = $2 \
             ORDER BY messages DESC, user_id LIMIT $3",
        )
        .bind(chat_id)
        .bind(day)
        .bind(limit.clamp(1, 20))
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn top_commands(
        pool: &PgPool,
        chat_id: i64,
        day: &str,
        limit: i64,
    ) -> R<Vec<(String, i64)>> {
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT command, count FROM chat_command_daily WHERE chat_id = $1 AND day = $2 \
             ORDER BY count DESC, command LIMIT $3",
        )
        .bind(chat_id)
        .bind(day)
        .bind(limit.clamp(1, 20))
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }
}

/// Night mode schedule: start/end minute of day plus the lock types applied.
pub mod night_mode {
    use super::*;

    pub async fn get(pool: &PgPool, chat_id: i64) -> R<Option<(bool, i32, i32, String)>> {
        let row: Option<(bool, i32, i32, String)> = sqlx::query_as(
            "SELECT enabled, start_minute, end_minute, lock_types FROM night_mode_settings \
             WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(row)
    }

    pub async fn set(
        pool: &PgPool,
        chat_id: i64,
        start_minute: i32,
        end_minute: i32,
        lock_types: &str,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO night_mode_settings (chat_id, enabled, start_minute, end_minute, lock_types) \
             VALUES ($1, true, $2, $3, $4) \
             ON CONFLICT (chat_id) DO UPDATE SET enabled = true, \
               start_minute = EXCLUDED.start_minute, end_minute = EXCLUDED.end_minute, \
               lock_types = EXCLUDED.lock_types",
        )
        .bind(chat_id)
        .bind(start_minute)
        .bind(end_minute)
        .bind(lock_types)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn set_enabled(pool: &PgPool, chat_id: i64, on: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO night_mode_settings (chat_id, enabled) VALUES ($1, $2) \
             ON CONFLICT (chat_id) DO UPDATE SET enabled = EXCLUDED.enabled",
        )
        .bind(chat_id)
        .bind(on)
        .execute(pool)
        .await?;
        Ok(())
    }
}

/// Normalized membership rows (`chat_members`), written on join/leave.
pub mod chat_members {
    use super::*;

    pub async fn add(pool: &PgPool, chat_id: i64, user_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO chat_members (chat_id, user_id) VALUES ($1, $2) \
             ON CONFLICT (chat_id, user_id) DO NOTHING",
        )
        .bind(chat_id)
        .bind(user_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn remove(pool: &PgPool, chat_id: i64, user_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM chat_members WHERE chat_id = $1 AND user_id = $2")
            .bind(chat_id)
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn count(pool: &PgPool, chat_id: i64) -> R<i64> {
        let row: (i64,) = sqlx::query_as("SELECT count(*) FROM chat_members WHERE chat_id = $1")
            .bind(chat_id)
            .fetch_one(pool)
            .await?;
        Ok(row.0)
    }
}

/// Weekly backup delivery settings.
pub mod backup_cfg {
    use super::*;

    pub async fn set_enabled(pool: &PgPool, chat_id: i64, on: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO backup_settings (chat_id, enabled, updated_at) VALUES ($1, $2, now()) \
             ON CONFLICT (chat_id) DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = now()",
        )
        .bind(chat_id)
        .bind(on)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn enabled(pool: &PgPool, chat_id: i64) -> R<bool> {
        let row: Option<(bool,)> =
            sqlx::query_as("SELECT enabled FROM backup_settings WHERE chat_id = $1")
                .bind(chat_id)
                .fetch_optional(pool)
                .await?;
        Ok(row.map(|r| r.0).unwrap_or(false))
    }

    /// Chats whose weekly backup is due.
    pub async fn due(pool: &PgPool) -> R<Vec<i64>> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT chat_id FROM backup_settings WHERE enabled = true \
             AND (last_sent_at IS NULL OR last_sent_at < now() - interval '7 days') LIMIT 20",
        )
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    pub async fn mark(pool: &PgPool, chat_id: i64) -> R<()> {
        sqlx::query("UPDATE backup_settings SET last_sent_at = now() WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(())
    }
}

/// Messages that must stay pinned.
pub mod permapins {
    use super::*;

    pub async fn add(pool: &PgPool, chat_id: i64, message_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO permapins (chat_id, message_id) VALUES ($1, $2) \
             ON CONFLICT (chat_id, message_id) DO NOTHING",
        )
        .bind(chat_id)
        .bind(message_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn remove(pool: &PgPool, chat_id: i64, message_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM permapins WHERE chat_id = $1 AND message_id = $2")
            .bind(chat_id)
            .bind(message_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list(pool: &PgPool, chat_id: i64) -> R<Vec<i64>> {
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT message_id FROM permapins WHERE chat_id = $1 ORDER BY created_at DESC LIMIT 20",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }
}
