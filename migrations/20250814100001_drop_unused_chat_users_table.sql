-- ferris-rs: upstream migration failed on plain PostgreSQL because it tried to
-- DROP INDEX the primary-key index of chat_users before dropping the table.
-- The intent (remove the unused join table) is preserved:
DROP TABLE IF EXISTS chat_users CASCADE;
