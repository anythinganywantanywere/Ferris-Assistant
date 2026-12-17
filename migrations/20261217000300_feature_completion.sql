-- Feature completion: media notes/filters, rules button, report actions,
-- per-media flood limits, new-member-only locks, greeting auto-delete,
-- scheduled backups and permanent pins.

-- Separate flood limit for media messages (0 = same as text limit).
ALTER TABLE antiflood_settings ADD COLUMN IF NOT EXISTS media_limit BIGINT NOT NULL DEFAULT 0;

-- Locks that only apply to members inside the auto-mod "new member" window.
ALTER TABLE locks ADD COLUMN IF NOT EXISTS new_only BOOLEAN NOT NULL DEFAULT FALSE;

-- Auto-delete delay for greeting messages, in seconds (0 = keep).
ALTER TABLE greetings ADD COLUMN IF NOT EXISTS welcome_delete_after INTEGER NOT NULL DEFAULT 0;
ALTER TABLE greetings ADD COLUMN IF NOT EXISTS goodbye_delete_after INTEGER NOT NULL DEFAULT 0;

-- Weekly backup delivery to the chat's log channel.
CREATE TABLE IF NOT EXISTS backup_settings (
    chat_id BIGINT PRIMARY KEY,
    enabled BOOLEAN NOT NULL DEFAULT FALSE,
    last_sent_at TIMESTAMP WITH TIME ZONE,
    updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);

-- Messages that must stay pinned; re-pinned when someone unpins them.
CREATE TABLE IF NOT EXISTS permapins (
    chat_id BIGINT NOT NULL,
    message_id BIGINT NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    PRIMARY KEY (chat_id, message_id)
);

CREATE INDEX IF NOT EXISTS idx_permapins_chat ON permapins (chat_id);
