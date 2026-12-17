# Architecture

Ferris Assistant is a single Rust workspace. The binary in `crates/app` wires a
teloxide dispatcher to a PostgreSQL pool and a Redis cache; everything else is a
library crate.

## Crates

| Crate | Responsibility |
|---|---|
| `ferris-core` | `Config` (env), logging setup, shared error types |
| `ferris-db` | sqlx models, repositories (`repo`, `repo_more`), migrations runner |
| `ferris-cache` | Redis wrapper: read-through `get_or_load`, single-flight, invalidation |
| `ferris-bot` | Commands, dispatcher schema, watchers, i18n (Fluent), help catalogue, stats buffer |
| `ferris-app` | Binary: config load, migrations, dispatcher, webhook/polling, HTTP endpoints, scheduler |
| `ferris-import-legacy` | One-shot importer for the legacy database |

## Message flow

1. Telegram delivers an update (webhook on `/ferris` or long polling).
2. `ferris_bot::schema()` routes it: commands first, then join / leave / pin
   change / sticker / text watchers, then callbacks (`captcha:`, `help:`,
   `cmd:`, `setg:`, `logcat:`, `ham:`, `rep:`, `run:`) and inline queries.
3. The command filter enforces the per-user cooldown, anonymous-admin policy,
   the audit line (honouring `log_channels.cat_admin`), per-command counters and
   the `/disable` list before the handler runs.
4. `cmd_protect::on_text` is the group message pipeline: captcha answers, linked
   channel cleanup, AFK, sed, global/federation bans, antispam, auto-mod, locks,
   blacklist, antiflood, `/tell` delivery, `@admin` reports, reactions, then
   notes/filters.
5. Handlers answer through `util::send_t` (localized, HTML-escaped, optionally
   ephemeral) or the Bot API directly.

## Data

- `chats`, `users`, `chat_members` — identity; `users.last_activity` feeds `/zombies`.
- `greetings` — welcome/goodbye text, media, buttons, auto-delete timer.
- `notes`, `filters`, `rules` — saved content (text, media, inline buttons).
- `locks`, `blacklists`, `antiflood_settings`, `captcha_settings` — protection.
- `spam_filter_settings`, `spam_db_settings`, `ai_spam_settings`, `spam_samples`,
  `spam_alerts` — antispam and the review queue.
- `automod_settings`, `automod_exempt`, `chat_join_log` — new-member link/forward
  filtering.
- `federations`, `federation_chats`, `federation_bans`, `federation_admins`,
  `federation_subs` — federations.
- `log_channels` — per-category audit routing.
- `chat_daily_stats`, `chat_hourly_stats`, `chat_member_daily_stats`,
  `chat_command_daily` — counters written by the in-memory stats buffer and read
  by `/stats`, `/top`, `/rank` and the digest.
- `permapins`, `backup_settings`, `settings` tables — feature state.

Migrations live in `migrations/` and run on start when `AUTO_MIGRATE=true`.
Never edit an applied migration: sqlx stores its SHA-384 checksum.

## Background work

`ferris_app::tasks` ticks every 30 s under `pg_try_advisory_lock(99001122)`:
flush the stats buffer, purge spam alerts (7 d) and join records (180 d), apply
night mode, send due digests, recurring messages and weekly backups.

## HTTP

`/health` (JSON), `/ready` (DB + Redis probe), `/metrics` (Prometheus),
`/stats` (JSON counters), `/dashboard` (small read-only HTML page). The Telegram
webhook is mounted at the path in `WEBHOOK_DOMAIN`; `WEBHOOK_ALLOW_TELEGRAM=1`
restricts it to Telegram's published address ranges.

## Testing

- Unit tests in the library crates (parsers, i18n, help HTML, msglog).
- `crates/bot/tests/mock_api.rs` runs the real handlers against an in-process
  axum mock of the Bot API and a real Postgres/Redis, asserting the requests the
  bot actually sends.
- `crates/db/tests/integration.rs` and `crates/cache/tests/integration.rs` cover
  the data layer; both skip when `DATABASE_URL` / `REDIS_TEST_URL` are unset.
