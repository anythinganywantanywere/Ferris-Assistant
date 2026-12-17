-- Spam review queue, auto-moderation settings and join tracking.
--
-- spam_alerts keeps the text of a message the antispam filter removed so an
-- admin can still label it as ham from the alert buttons. Rows are purged
-- after a week by the scheduler.
CREATE TABLE IF NOT EXISTS spam_alerts (
    id BIGSERIAL PRIMARY KEY,
    chat_id BIGINT NOT NULL,
    alert_chat_id BIGINT NOT NULL,
    alert_msg_id BIGINT NOT NULL,
    text TEXT NOT NULL,
    normalized TEXT NOT NULL,
    sender_id BIGINT NOT NULL DEFAULT 0,
    reason TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_spam_alerts_chat ON spam_alerts (chat_id, id DESC);

-- automod_settings: link / forward blocking, optionally limited to members who
-- joined recently, with a domain allowlist.
CREATE TABLE IF NOT EXISTS automod_settings (
    chat_id BIGINT PRIMARY KEY,
    enabled BOOLEAN NOT NULL DEFAULT FALSE,
    block_links BOOLEAN NOT NULL DEFAULT TRUE,
    block_forwards BOOLEAN NOT NULL DEFAULT FALSE,
    new_members_only BOOLEAN NOT NULL DEFAULT TRUE,
    new_member_days INTEGER NOT NULL DEFAULT 7 CHECK (new_member_days >= 0),
    domain_allowlist TEXT[] NOT NULL DEFAULT '{}',
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

-- chat_join_log: first-seen join time per (chat, user), used by auto-mod to
-- decide whether someone still counts as a new member.
CREATE TABLE IF NOT EXISTS chat_join_log (
    chat_id BIGINT NOT NULL,
    user_id BIGINT NOT NULL,
    joined_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    PRIMARY KEY (chat_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_chat_join_log_user ON chat_join_log (user_id, chat_id);
