-- /tell: leave a message for a member, delivered the next time they talk here.
CREATE TABLE IF NOT EXISTS tells (
    id BIGSERIAL PRIMARY KEY,
    chat_id BIGINT NOT NULL,
    from_id BIGINT NOT NULL,
    to_user_id BIGINT NOT NULL,
    text TEXT NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_tells_chat_user ON tells (chat_id, to_user_id);
