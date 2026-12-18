-- Remove schema that the Rust port never reads or writes.
--
-- These tables came from the original Python bot. Nothing in this workspace
-- references them (verified with a column-level scan), and the legacy importer
-- only copies `users` and `chats`, so dropping them is safe.

DROP TABLE IF EXISTS stored_messages CASCADE;
DROP TABLE IF EXISTS captcha_attempts CASCADE;
DROP TABLE IF EXISTS captcha_muted_users CASCADE;
DROP TABLE IF EXISTS join_request_captchas CASCADE;
DROP TABLE IF EXISTS moderation_events CASCADE;
DROP TABLE IF EXISTS probation_members CASCADE;
DROP TABLE IF EXISTS report_auto_mutes CASCADE;
DROP TABLE IF EXISTS report_chat_settings CASCADE;
DROP TABLE IF EXISTS warn_entries CASCADE;
DROP TABLE IF EXISTS channels CASCADE;
DROP TABLE IF EXISTS disable_chat_settings CASCADE;

-- Unused columns on tables that are still in use.
ALTER TABLE greetings DROP COLUMN IF EXISTS clean_service_settings;
ALTER TABLE notes
    DROP COLUMN IF EXISTS is_protected,
    DROP COLUMN IF EXISTS no_notif,
    DROP COLUMN IF EXISTS web_preview;
ALTER TABLE warns_settings DROP COLUMN IF EXISTS warn_action_time;
ALTER TABLE antiflood_settings DROP COLUMN IF EXISTS delete_antiflood_message;
ALTER TABLE spam_filter_settings DROP COLUMN IF EXISTS enabled_at;
ALTER TABLE recurring_messages
    DROP COLUMN IF EXISTS delete_previous,
    DROP COLUMN IF EXISTS ends_at,
    DROP COLUMN IF EXISTS thread_id;
ALTER TABLE ban_records DROP COLUMN IF EXISTS source_detail;
