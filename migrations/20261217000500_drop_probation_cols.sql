-- Probation is enforced with a duration only; the message-count and minimum
-- length columns were never read by the Rust port.
ALTER TABLE probation_settings
    DROP COLUMN IF EXISTS message_count,
    DROP COLUMN IF EXISTS min_length;
