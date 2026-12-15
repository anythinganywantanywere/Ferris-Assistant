-- ferris-rs: tables for features ported from Ferris-Assistant (MIT, Arumi)
-- that the base schema does not provide.

CREATE TABLE IF NOT EXISTS gbans (
    user_id BIGINT PRIMARY KEY,
    reason TEXT,
    banned_by BIGINT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS afk_users (
    user_id BIGINT PRIMARY KEY,
    chat_id BIGINT,
    reason TEXT,
    since TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS blacklist_settings (
    chat_id BIGINT PRIMARY KEY,
    action TEXT NOT NULL DEFAULT 'delete',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS sticker_bl (
    chat_id BIGINT NOT NULL,
    sticker_id TEXT NOT NULL,
    PRIMARY KEY (chat_id, sticker_id)
);

CREATE TABLE IF NOT EXISTS sticker_bl_settings (
    chat_id BIGINT PRIMARY KEY,
    action TEXT NOT NULL DEFAULT 'delete',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS cleaner_settings (
    chat_id BIGINT PRIMARY KEY,
    cleanservice BOOLEAN NOT NULL DEFAULT false,
    cleanbluetext BOOLEAN NOT NULL DEFAULT false,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS user_info (
    user_id BIGINT PRIMARY KEY,
    bio TEXT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS reactions_extra (
    chat_id BIGINT NOT NULL,
    keyword TEXT NOT NULL,
    emoji TEXT NOT NULL,
    PRIMARY KEY (chat_id, keyword)
);

ALTER TABLE federations ADD COLUMN IF NOT EXISTS rules TEXT;
