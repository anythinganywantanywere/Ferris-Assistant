//! Repositories over the database schema. All queries use bound parameters.

use sqlx::PgPool;

use crate::DbError;
use crate::models::*;

pub use crate::repo_more::{
    Snapshot, antiflood, antispam_cfg, automod, backup_cfg, bans, captcha, captcha_cfg,
    chat_members, chat_stats, features_extra, fed_extra, fed_join, federations, ferris,
    ferris_extra, ferris_extra2, greetings, logchannels, night_mode, permapins, pins, reports,
    settings_toggle, spam_alerts, tasks_cfg,
};

type R<T> = Result<T, DbError>;

pub mod users {
    use super::*;

    pub async fn upsert(
        pool: &PgPool,
        user_id: i64,
        username: Option<&str>,
        name: Option<&str>,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO users (user_id, username, name, language, created_at, updated_at) \
             VALUES ($1, $2, $3, 'en', now(), now()) \
             ON CONFLICT (user_id) DO UPDATE SET \
               username = COALESCE(EXCLUDED.username, users.username), \
               name = COALESCE(EXCLUDED.name, users.name), \
               updated_at = now()",
        )
        .bind(user_id)
        .bind(username)
        .bind(name)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn get(pool: &PgPool, user_id: i64) -> R<Option<User>> {
        let u = sqlx::query_as::<_, User>(
            "SELECT user_id, username, name, language FROM users WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
        Ok(u)
    }

    /// Record that the user was seen (used by `/zombies`).
    pub async fn touch_activity(pool: &PgPool, user_id: i64) -> R<()> {
        sqlx::query("UPDATE users SET last_activity = now() WHERE user_id = $1")
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn set_language(pool: &PgPool, user_id: i64, lang: &str) -> R<()> {
        sqlx::query("UPDATE users SET language = $2, updated_at = now() WHERE user_id = $1")
            .bind(user_id)
            .bind(lang)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn by_username(pool: &PgPool, username: &str) -> R<Option<i64>> {
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT user_id FROM users WHERE lower(username) = lower($1) ORDER BY updated_at DESC LIMIT 1",
        )
        .bind(username)
        .fetch_optional(pool)
        .await?;
        Ok(row.map(|r| r.0))
    }
}

pub mod chats {
    use super::*;

    pub async fn upsert(pool: &PgPool, chat_id: i64, chat_name: Option<&str>) -> R<()> {
        sqlx::query(
            "INSERT INTO chats (chat_id, chat_name, language, is_inactive, created_at, updated_at) \
             VALUES ($1, $2, 'en', false, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET \
               chat_name = COALESCE(EXCLUDED.chat_name, chats.chat_name), \
               updated_at = now()",
        )
        .bind(chat_id)
        .bind(chat_name)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn get(pool: &PgPool, chat_id: i64) -> R<Option<Chat>> {
        let c = sqlx::query_as::<_, Chat>(
            "SELECT chat_id, chat_name, language, is_inactive FROM chats WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(c)
    }

    pub async fn set_language(pool: &PgPool, chat_id: i64, lang: &str) -> R<()> {
        sqlx::query("UPDATE chats SET language = $2, updated_at = now() WHERE chat_id = $1")
            .bind(chat_id)
            .bind(lang)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn all(pool: &PgPool) -> R<Vec<(i64, Option<String>)>> {
        let rows: Vec<(i64, Option<String>)> =
            sqlx::query_as("SELECT chat_id, chat_name FROM chats ORDER BY chat_id")
                .fetch_all(pool)
                .await?;
        Ok(rows)
    }
}

pub mod warns {
    use super::*;

    pub async fn settings(pool: &PgPool, chat_id: i64) -> R<Option<WarnSettings>> {
        let s = sqlx::query_as::<_, WarnSettings>(
            "SELECT chat_id, warn_limit, warn_mode FROM warns_settings WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(s)
    }

    pub async fn ensure_settings(pool: &PgPool, chat_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO warns_settings (chat_id, warn_limit, warn_mode, created_at, updated_at) \
             VALUES ($1, 3, 'mute', now(), now()) ON CONFLICT (chat_id) DO NOTHING",
        )
        .bind(chat_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn set_limit(pool: &PgPool, chat_id: i64, limit: i64) -> R<()> {
        ensure_settings(pool, chat_id).await?;
        sqlx::query(
            "UPDATE warns_settings SET warn_limit = $2, updated_at = now() WHERE chat_id = $1",
        )
        .bind(chat_id)
        .bind(limit)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn set_mode(pool: &PgPool, chat_id: i64, mode: &str) -> R<()> {
        ensure_settings(pool, chat_id).await?;
        sqlx::query(
            "UPDATE warns_settings SET warn_mode = $2, updated_at = now() WHERE chat_id = $1",
        )
        .bind(chat_id)
        .bind(mode)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn get_user(pool: &PgPool, chat_id: i64, user_id: i64) -> R<Option<WarnUser>> {
        let w = sqlx::query_as::<_, WarnUser>(
            "SELECT user_id, chat_id, num_warns, warns FROM warns_users \
             WHERE chat_id = $1 AND user_id = $2",
        )
        .bind(chat_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
        Ok(w)
    }

    /// Add one warn (JSON object with `reason`/`admin_id`/`time`) and return the new count.
    pub async fn add(pool: &PgPool, chat_id: i64, user_id: i64, warn: serde_json::Value) -> R<i64> {
        let row: (i64,) = sqlx::query_as(
            "INSERT INTO warns_users (user_id, chat_id, num_warns, warns, created_at, updated_at) \
             VALUES ($1, $2, 1, jsonb_build_array($3::jsonb), now(), now()) \
             ON CONFLICT (user_id, chat_id) DO UPDATE SET \
               num_warns = COALESCE(warns_users.num_warns, 0) + 1, \
               warns = COALESCE(warns_users.warns, '[]'::jsonb) || jsonb_build_array($3::jsonb), \
               updated_at = now() \
             RETURNING COALESCE(num_warns, 0)",
        )
        .bind(user_id)
        .bind(chat_id)
        .bind(sqlx::types::Json(warn))
        .fetch_one(pool)
        .await?;
        Ok(row.0)
    }

    pub async fn reset(pool: &PgPool, chat_id: i64, user_id: i64) -> R<()> {
        sqlx::query("DELETE FROM warns_users WHERE chat_id = $1 AND user_id = $2")
            .bind(chat_id)
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    /// Remove the most recent warn; returns the remaining count (None if no row).
    pub async fn remove_last(pool: &PgPool, chat_id: i64, user_id: i64) -> R<Option<i64>> {
        let row: Option<(Option<i64>, Option<serde_json::Value>)> = sqlx::query_as(
            "SELECT num_warns, warns FROM warns_users WHERE chat_id = $1 AND user_id = $2",
        )
        .bind(chat_id)
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
        let Some((_, warns)) = row else {
            return Ok(None);
        };
        let mut items: Vec<serde_json::Value> = match warns {
            Some(serde_json::Value::Array(a)) => a,
            _ => Vec::new(),
        };
        items.pop();
        let remaining = items.len() as i64;
        if remaining == 0 {
            reset(pool, chat_id, user_id).await?;
        } else {
            sqlx::query(
                "UPDATE warns_users SET num_warns = $3, warns = $4, updated_at = now() \
                 WHERE chat_id = $1 AND user_id = $2",
            )
            .bind(chat_id)
            .bind(user_id)
            .bind(remaining)
            .bind(sqlx::types::Json(serde_json::Value::Array(items)))
            .execute(pool)
            .await?;
        }
        Ok(Some(remaining))
    }
}

pub mod notes {
    use super::*;

    pub async fn get(pool: &PgPool, chat_id: i64, name: &str) -> R<Option<Note>> {
        let n = sqlx::query_as::<_, Note>(
            "SELECT id, chat_id, note_name, note_content, file_id, msg_type, buttons FROM notes \
             WHERE chat_id = $1 AND note_name = $2",
        )
        .bind(chat_id)
        .bind(name)
        .fetch_optional(pool)
        .await?;
        Ok(n)
    }

    pub async fn save(pool: &PgPool, chat_id: i64, name: &str, content: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO notes (chat_id, note_name, note_content, created_at, updated_at) \
             VALUES ($1, $2, $3, now(), now()) \
             ON CONFLICT (chat_id, note_name) DO UPDATE SET \
               note_content = EXCLUDED.note_content, updated_at = now()",
        )
        .bind(chat_id)
        .bind(name)
        .bind(content)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Save a note that carries media and/or inline buttons.
    pub async fn save_media(
        pool: &PgPool,
        chat_id: i64,
        name: &str,
        content: &str,
        file_id: Option<&str>,
        msg_type: Option<i64>,
        buttons: Option<&serde_json::Value>,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO notes (chat_id, note_name, note_content, file_id, msg_type, buttons, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, now(), now()) \
             ON CONFLICT (chat_id, note_name) DO UPDATE SET \
               note_content = EXCLUDED.note_content, file_id = EXCLUDED.file_id, \
               msg_type = EXCLUDED.msg_type, buttons = EXCLUDED.buttons, updated_at = now()",
        )
        .bind(chat_id)
        .bind(name)
        .bind(content)
        .bind(file_id)
        .bind(msg_type)
        .bind(buttons)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn delete(pool: &PgPool, chat_id: i64, name: &str) -> R<bool> {
        let res = sqlx::query("DELETE FROM notes WHERE chat_id = $1 AND note_name = $2")
            .bind(chat_id)
            .bind(name)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list(pool: &PgPool, chat_id: i64) -> R<Vec<Note>> {
        let rows = sqlx::query_as::<_, Note>(
            "SELECT id, chat_id, note_name, note_content, file_id, msg_type, buttons FROM notes \
             WHERE chat_id = $1 ORDER BY note_name",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }
}

pub mod filters {
    use super::*;

    pub async fn get(pool: &PgPool, chat_id: i64, keyword: &str) -> R<Option<Filter>> {
        let f = sqlx::query_as::<_, Filter>(
            "SELECT id, chat_id, keyword, filter_reply, fileid AS file_id, msgtype AS msg_type, \
             filter_buttons AS buttons, nonotif FROM filters \
             WHERE chat_id = $1 AND lower(keyword) = lower($2)",
        )
        .bind(chat_id)
        .bind(keyword)
        .fetch_optional(pool)
        .await?;
        Ok(f)
    }

    pub async fn save(pool: &PgPool, chat_id: i64, keyword: &str, reply: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO filters (chat_id, keyword, filter_reply, created_at, updated_at) \
             VALUES ($1, $2, $3, now(), now()) \
             ON CONFLICT (chat_id, keyword) DO UPDATE SET \
               filter_reply = EXCLUDED.filter_reply, updated_at = now()",
        )
        .bind(chat_id)
        .bind(keyword)
        .bind(reply)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Save a filter that replies with media and/or inline buttons.
    #[allow(clippy::too_many_arguments)]
    pub async fn save_media(
        pool: &PgPool,
        chat_id: i64,
        keyword: &str,
        reply: &str,
        file_id: Option<&str>,
        msg_type: Option<i64>,
        buttons: Option<&serde_json::Value>,
        nonotif: bool,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO filters (chat_id, keyword, filter_reply, fileid, msgtype, filter_buttons, nonotif, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, now(), now()) \
             ON CONFLICT (chat_id, keyword) DO UPDATE SET \
               filter_reply = EXCLUDED.filter_reply, fileid = EXCLUDED.fileid, \
               msgtype = EXCLUDED.msgtype, filter_buttons = EXCLUDED.filter_buttons, \
               nonotif = EXCLUDED.nonotif, updated_at = now()",
        )
        .bind(chat_id)
        .bind(keyword)
        .bind(reply)
        .bind(file_id)
        .bind(msg_type)
        .bind(buttons)
        .bind(nonotif)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn delete(pool: &PgPool, chat_id: i64, keyword: &str) -> R<bool> {
        let res =
            sqlx::query("DELETE FROM filters WHERE chat_id = $1 AND lower(keyword) = lower($2)")
                .bind(chat_id)
                .bind(keyword)
                .execute(pool)
                .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list(pool: &PgPool, chat_id: i64) -> R<Vec<Filter>> {
        let rows = sqlx::query_as::<_, Filter>(
            "SELECT id, chat_id, keyword, filter_reply, fileid AS file_id, msgtype AS msg_type, \
             filter_buttons AS buttons, nonotif FROM filters \
             WHERE chat_id = $1 ORDER BY keyword",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn clear_all(pool: &PgPool, chat_id: i64) -> R<u64> {
        let res = sqlx::query("DELETE FROM filters WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected())
    }
}

pub mod rules {
    use super::*;

    pub async fn get(pool: &PgPool, chat_id: i64) -> R<Option<Rule>> {
        let r = sqlx::query_as::<_, Rule>(
            "SELECT id, chat_id, rules, private, rules_btn FROM rules WHERE chat_id = $1",
        )
        .bind(chat_id)
        .fetch_optional(pool)
        .await?;
        Ok(r)
    }

    pub async fn set(pool: &PgPool, chat_id: i64, rules: &str) -> R<()> {
        sqlx::query(
            "INSERT INTO rules (chat_id, rules, created_at, updated_at) \
             VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET rules = EXCLUDED.rules, updated_at = now()",
        )
        .bind(chat_id)
        .bind(rules)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn set_private(pool: &PgPool, chat_id: i64, on: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO rules (chat_id, private, created_at, updated_at) VALUES ($1, $2, now(), now()) \
             ON CONFLICT (chat_id) DO UPDATE SET private = EXCLUDED.private, updated_at = now()",
        )
        .bind(chat_id)
        .bind(on)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn clear(pool: &PgPool, chat_id: i64) -> R<()> {
        sqlx::query("UPDATE rules SET rules = '', updated_at = now() WHERE chat_id = $1")
            .bind(chat_id)
            .execute(pool)
            .await?;
        Ok(())
    }
}

pub mod locks {
    use super::*;

    pub async fn is_locked(pool: &PgPool, chat_id: i64, lock_type: &str) -> R<bool> {
        let row: Option<(Option<bool>,)> =
            sqlx::query_as("SELECT locked FROM locks WHERE chat_id = $1 AND lock_type = $2")
                .bind(chat_id)
                .bind(lock_type)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0).unwrap_or(false))
    }

    pub async fn set(pool: &PgPool, chat_id: i64, lock_type: &str, locked: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO locks (chat_id, lock_type, locked, created_at, updated_at) \
             VALUES ($1, $2, $3, now(), now()) \
             ON CONFLICT (chat_id, lock_type) DO UPDATE SET \
               locked = EXCLUDED.locked, updated_at = now()",
        )
        .bind(chat_id)
        .bind(lock_type)
        .bind(locked)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Lock state plus whether it only applies to new members.
    pub async fn get(pool: &PgPool, chat_id: i64, lock_type: &str) -> R<Option<(bool, bool)>> {
        let row: Option<(Option<bool>, Option<bool>)> = sqlx::query_as(
            "SELECT locked, new_only FROM locks WHERE chat_id = $1 AND lock_type = $2",
        )
        .bind(chat_id)
        .bind(lock_type)
        .fetch_optional(pool)
        .await?;
        Ok(row.map(|(l, n)| (l.unwrap_or(false), n.unwrap_or(false))))
    }

    pub async fn set_new_only(
        pool: &PgPool,
        chat_id: i64,
        lock_type: &str,
        new_only: bool,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO locks (chat_id, lock_type, locked, new_only, created_at, updated_at) \
             VALUES ($1, $2, true, $3, now(), now()) \
             ON CONFLICT (chat_id, lock_type) DO UPDATE SET \
               locked = true, new_only = EXCLUDED.new_only, updated_at = now()",
        )
        .bind(chat_id)
        .bind(lock_type)
        .bind(new_only)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn list_locked(pool: &PgPool, chat_id: i64) -> R<Vec<Lock>> {
        let rows = sqlx::query_as::<_, Lock>(
            "SELECT chat_id, lock_type, locked, new_only FROM locks \
             WHERE chat_id = $1 AND locked = true ORDER BY lock_type",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }
}

pub mod blacklists {
    use super::*;

    pub async fn add(
        pool: &PgPool,
        chat_id: i64,
        word: &str,
        action: Option<&str>,
        reason: Option<&str>,
    ) -> R<()> {
        sqlx::query(
            "INSERT INTO blacklists (chat_id, word, action, reason, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, now(), now()) \
             ON CONFLICT (chat_id, word) DO UPDATE SET \
               action = COALESCE(EXCLUDED.action, blacklists.action), \
               reason = COALESCE(EXCLUDED.reason, blacklists.reason), \
               updated_at = now()",
        )
        .bind(chat_id)
        .bind(word)
        .bind(action)
        .bind(reason)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn remove(pool: &PgPool, chat_id: i64, word: &str) -> R<bool> {
        let res = sqlx::query("DELETE FROM blacklists WHERE chat_id = $1 AND word = $2")
            .bind(chat_id)
            .bind(word)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list(pool: &PgPool, chat_id: i64) -> R<Vec<BlacklistWord>> {
        let rows = sqlx::query_as::<_, BlacklistWord>(
            "SELECT chat_id, word, action, reason FROM blacklists \
             WHERE chat_id = $1 ORDER BY word",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }
}

pub mod disable {
    use super::*;

    pub async fn is_disabled(pool: &PgPool, chat_id: i64, command: &str) -> R<bool> {
        let row: Option<(Option<bool>,)> =
            sqlx::query_as("SELECT disabled FROM disable WHERE chat_id = $1 AND command = $2")
                .bind(chat_id)
                .bind(command)
                .fetch_optional(pool)
                .await?;
        Ok(row.and_then(|r| r.0).unwrap_or(false))
    }

    pub async fn set(pool: &PgPool, chat_id: i64, command: &str, disabled: bool) -> R<()> {
        sqlx::query(
            "INSERT INTO disable (chat_id, command, disabled, created_at, updated_at) \
             VALUES ($1, $2, $3, now(), now()) \
             ON CONFLICT (chat_id, command) DO UPDATE SET \
               disabled = EXCLUDED.disabled, updated_at = now()",
        )
        .bind(chat_id)
        .bind(command)
        .bind(disabled)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn list(pool: &PgPool, chat_id: i64) -> R<Vec<DisabledCommand>> {
        let rows = sqlx::query_as::<_, DisabledCommand>(
            "SELECT chat_id, command, disabled FROM disable \
             WHERE chat_id = $1 AND disabled = true ORDER BY command",
        )
        .bind(chat_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }
}

pub mod devs {
    use super::*;

    pub async fn get(pool: &PgPool, user_id: i64) -> R<Option<Dev>> {
        let d =
            sqlx::query_as::<_, Dev>("SELECT user_id, is_dev, sudo FROM devs WHERE user_id = $1")
                .bind(user_id)
                .fetch_optional(pool)
                .await?;
        Ok(d)
    }

    pub async fn add(pool: &PgPool, user_id: i64) -> R<()> {
        sqlx::query(
            "INSERT INTO devs (user_id, is_dev, created_at, updated_at) \
             VALUES ($1, true, now(), now()) ON CONFLICT (user_id) DO NOTHING",
        )
        .bind(user_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    pub async fn remove(pool: &PgPool, user_id: i64) -> R<bool> {
        let res = sqlx::query("DELETE FROM devs WHERE user_id = $1")
            .bind(user_id)
            .execute(pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}
