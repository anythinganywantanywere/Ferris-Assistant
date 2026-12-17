-- Audit fixes: captcha image mode, wider timeout, auto-mod exemptions,
-- per-chat command counters for the digest, join-log retention index.

-- The handler has accepted `image` since the PNG renderer landed, but the
-- original check constraint only allowed math/text, so the update failed and
-- the admin saw no reply at all.
ALTER TABLE captcha_settings DROP CONSTRAINT IF EXISTS captcha_settings_captcha_mode_check;
ALTER TABLE captcha_settings DROP CONSTRAINT IF EXISTS chk_captcha_mode;
ALTER TABLE captcha_settings
    ADD CONSTRAINT captcha_settings_captcha_mode_check
    CHECK (captcha_mode IN ('math', 'text', 'image'));

-- Image captchas need more than ten seconds to read and type.
ALTER TABLE captcha_settings DROP CONSTRAINT IF EXISTS captcha_settings_timeout_check;
ALTER TABLE captcha_settings DROP CONSTRAINT IF EXISTS chk_captcha_timeout_range;
ALTER TABLE captcha_settings
    ADD CONSTRAINT captcha_settings_timeout_check
    CHECK (timeout > 0 AND timeout <= 600);

-- Users who are never auto-modded for links/forwards (admins, bots, trusted).
CREATE TABLE IF NOT EXISTS automod_exempt (
    chat_id BIGINT NOT NULL,
    user_id BIGINT NOT NULL,
    added_by BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    PRIMARY KEY (chat_id, user_id)
);

-- Per-chat command counters so the daily digest can name the busiest commands.
CREATE TABLE IF NOT EXISTS chat_command_daily (
    chat_id BIGINT NOT NULL,
    day TEXT NOT NULL,
    command TEXT NOT NULL,
    count BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (chat_id, day, command)
);

CREATE INDEX IF NOT EXISTS idx_chat_join_log_joined ON chat_join_log (joined_at);
