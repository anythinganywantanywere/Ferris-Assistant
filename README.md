# Ferris Assistant

> A Telegram group management bot written in Rust — fast, modular, and self-hosted.

Ferris Assistant is a Telegram group management bot written in Rust — fast, modular, and self-hosted. It runs as a single binary, supports long polling and webhooks, stores data in PostgreSQL, caches Telegram admin lookups in Redis, and ships with a button-driven help menu covering all 229 commands.

[![Rust](https://img.shields.io/badge/Rust-1.100-f74c00?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Teloxide](https://img.shields.io/badge/Teloxide-0.17-4A90D9)](https://github.com/teloxide/teloxide)
[![PostgreSQL](https://img.shields.io/badge/PostgreSQL-16-336791?logo=postgresql&logoColor=white)](https://www.postgresql.org/)
[![Redis](https://img.shields.io/badge/Redis-7-DC382D?logo=redis&logoColor=white)](https://redis.io/)
[![Docker](https://img.shields.io/badge/Docker-Ready-2496ED?logo=docker&logoColor=white)](./Dockerfile)
[![License](https://img.shields.io/badge/License-MIT-22c55e)](LICENSE)

---

## Table of Contents

- [Features](#features)
- [Tech Stack](#tech-stack)
- [Project Structure](#project-structure)
- [Requirements](#requirements)
- [Quick Start](#quick-start)
- [Configuration](#configuration)
- [Running the Bot](#running-the-bot)
- [Webhook Mode](#webhook-mode)
- [Command Modules](#command-modules)
- [Inline Help Menu](#inline-help-menu)
- [Testing](#testing)
- [Docker & CI](#docker--ci)
- [Useful Examples](#useful-examples)
- [Internal Architecture](#internal-architecture)
- [Internationalization](#internationalization)
- [Contributing](#contributing)
- [Notes & Known Limits](#notes--known-limits)
- [Acknowledgements](#acknowledgements)
- [License](#license)

---

## Features

- **229 commands in 7 modules** — moderation, content, protection, admin, federation, extra tools, and core
- **Inline help menu** — `/start` or `/help` opens a fully button-driven browser (modules → paginated command list → per-command card with usage, example, and notes). No typing needed to explore.
- **Moderation** — ban, unban, kick, mute, warn with limits and actions, temp-ban, temp-mute, restrict, silent variants (`sban`, `skick`, `swarn`, `smute`), ban records, log channels
- **Content tools** — notes, keyword filters, rules, welcome/goodbye messages (text, photo/video/GIF/file, inline buttons), sticker blacklist, service-message cleanup
- **Protection** — permission locks, word blacklist with actions, antiflood, captcha challenge with inline button verification, anti-raid, link/forward auto-mod with a domain allowlist
- **Federation system** — create/join federations, fed bans propagated across chats, fed admins, subscriptions, fed logs
- **Approvals & join control** — approved users list, captcha for join requests, auto-approve
- **Extras** — AFK, keyword reactions, connections (PM ↔ chat), user bio/info, approvals, antispam toggles, digest/nightmode/probation settings, timezone, chat photo
- **Localization** — English and Indonesian (`/lang en|id`) via Fluent (`.ftl`) bundles, split per module and embedded at compile time; 120s language cache
- **Two run modes** — long polling for quick local runs, webhook + axum server for production
- **Stats & digest** — per-chat message/join/leave counters, command counts, `/top` and `/rank`, a daily `/digest` with the busiest hour, plus `/stats` JSON and `/dashboard`
- **Backups** — `/export`/`/import` JSON documents (schema v2) and a weekly `/backup` to the log channel
- **Ops-ready** — `/health`, `/ready`, Prometheus `/metrics`, graceful shutdown (SIGTERM)
- **PostgreSQL migrations** bundled and applied automatically on start (`AUTO_MIGRATE=true`)
- **Redis caching** with single-flight admin cache invalidation (`/admincache`)

---

## Tech Stack

| Layer | Choice |
|---|---|
| Runtime | Tokio (multi-threaded) |
| Telegram | Teloxide 0.17 (`macros`, `throttle`, `webhooks-axum`) |
| Database | PostgreSQL 16 + SQLx 0.9 |
| Cache | Redis 7 |
| HTTP | axum (`/health`, `/ready`, `/metrics`, webhook endpoint) |
| Config | dotenvy + serde |
| Logging | tracing / pretty_env_logger |

Workspace crates:

| Crate | Purpose |
|---|---|
| `ferris-core` | Config loading/validation, logging setup |
| `ferris-db` | PostgreSQL pool, migrations, repositories (`repo`, `repo_more`) |
| `ferris-cache` | Redis connection, admin cache, prefix invalidation |
| `ferris-bot` | Command schema, handlers, watchers, help catalogue, locales |
| `ferris-app` | Binary entry point: polling/webhook bootstrap, HTTP server, shutdown |
| `ferris-import-legacy` | One-off tool to import users/chats from a legacy bot database |

---

## Project Structure

```
ferris-assistant/
├── Cargo.toml                 # Workspace manifest
├── Dockerfile                 # Multi-stage release build
├── docker-compose.yml         # postgres + redis + bot
├── .env.example               # Example configuration
├── .github/workflows/ci.yml   # fmt / clippy / test on push & PR
├── locales/
│   ├── en/                    # English Fluent files (core, moderation, ...)
│   └── id/                    # Indonesian Fluent files
├── migrations/                # SQL migrations
├── docs/                      # Architecture, inventory, status, specs
├── analysis/                  # Mock Bot API servers + e2e scripts
└── crates/
    ├── core/                  # Config + logging
    ├── db/                    # SQLx models + repositories
    ├── cache/                 # Redis helpers
    ├── bot/                   # Handlers, schema, help catalogue, i18n
    ├── app/                   # main.rs, HTTP server
    └── import-legacy/         # legacy DB importer
```

---

## Requirements

- **Rust** 1.100+ (stable toolchain; `rustup` recommended)
- **PostgreSQL** 16 (or Docker)
- **Redis** 7 (or Docker)
- A Telegram bot token from [@BotFather](https://t.me/BotFather)
- Linux/macOS (Windows via WSL works too)

---

## Quick Start

```bash
# 1. Clone
git clone https://github.com/anythinganywantanywere/Ferris-Assistant.git
cd Ferris-Assistant

# 2. Configure
cp .env.example .env
# edit .env → set BOT_TOKEN, OWNER_ID, DATABASE_URL, REDIS_ADDRESS, ...

# 3. Start PostgreSQL + Redis (local Docker)
docker compose up -d postgres redis

# 4. Build & run (AUTO_MIGRATE=true applies migrations on boot)
cargo run --release -p ferris-app
```

On first run you should see the bot identity in the logs:

```
telegram bot identity id=... username=...
starting long polling
```

### Make the bot useful in a group

1. Add the bot to your group and **promote it to admin** (needed for ban/mute/pin/delete and for reading messages).
2. Either disable privacy mode in @BotFather (`/setprivacy` → Disable) or keep the bot as admin.
3. Send `/start` in the group to open the menu, or `/help`.
4. Optional: `/lang id` for Indonesian.

---

## Configuration

All configuration is via environment variables (`.env` is loaded automatically).

| Variable | Required | Default | Description |
|---|---|---|---|
| `BOT_TOKEN` | ✅ | — | Telegram bot token from @BotFather |
| `DATABASE_URL` | ✅ | — | PostgreSQL URL, e.g. `postgres://ferris:password@127.0.0.1:55432/ferris_rs?sslmode=disable` |
| `REDIS_ADDRESS` | — | `localhost:6379` | Redis host:port |
| `REDIS_DB` | — | `0` | Redis database index |
| `OWNER_ID` | — | — | Telegram user ID of the bot owner |
| `MESSAGE_DUMP` | — | — | Chat ID for dumping errors/notices |
| `HTTP_PORT` | — | `8080` | Port for `/health`, `/ready`, `/metrics` and webhook |
| `USE_WEBHOOKS` | — | `false` | `true` = webhook mode, `false` = long polling |
| `WEBHOOK_DOMAIN` | webhook only | — | Public HTTPS URL, e.g. `https://bot.example.com/ferris` |
| `WEBHOOK_SECRET` | webhook only | — | Secret token Telegram must send in `X-Telegram-Bot-Api-Secret-Token` |
| `ENABLED_LOCALES` | — | `en` | Comma-separated locales, e.g. `en,id` |
| `AUTO_MIGRATE` | — | `false` | Run bundled SQL migrations on startup |
| `DROP_PENDING_UPDATES` | — | `false` | Drop queued updates when starting |
| `DEBUG` | — | `false` | Verbose development logging |
| `RUST_LOG` | — | `info` | Log filter (`debug`, `info`, `warn`, ...) |

> Never commit your `.env` — it is already in `.gitignore`.

---

## Running the Bot

### Long polling (development / simple hosting)

```bash
USE_WEBHOOKS=false cargo run --release -p ferris-app
```

The HTTP server still starts on `HTTP_PORT` for health and metrics.

### Release binary

```bash
cargo build --release -p ferris-app
./target/release/ferris-app
```

### systemd example (VPS)

```ini
[Unit]
Description=Ferris Assistant
After=network.target postgresql.service redis.service

[Service]
WorkingDirectory=/opt/ferris-assistant
EnvironmentFile=/opt/ferris-assistant/.env
ExecStart=/opt/ferris-assistant/ferris-app
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
```

### Endpoints

| Endpoint | Response |
|---|---|
| `GET /health` | `ok` (process alive) |
| `GET /ready` | `ready` |
| `GET /metrics` | Prometheus text (`ferris_up`, `ferris_commands_total`, ...) |

---

## Webhook Mode

Webhook mode runs an axum server that both receives Telegram updates and serves the health endpoints.

```env
USE_WEBHOOKS=true
HTTP_PORT=8080
WEBHOOK_DOMAIN=https://bot.example.com/ferris
WEBHOOK_SECRET=change-me-to-a-long-random-string
```

On start the bot calls `setWebhook` with your URL and secret automatically. Point your reverse proxy or tunnel at `http://localhost:8080` for the same path.

Example with Cloudflare Tunnel:

```yaml
# ~/.cloudflared/config.yml
ingress:
  - hostname: bot.example.com
    path: ^/ferris
    service: http://localhost:8080
  - service: http_status:404
```

Then:

```bash
cloudflared tunnel route dns <tunnel> bot.example.com
cloudflared tunnel ingress validate
cloudflared tunnel run <tunnel>
```

Verify with:

```bash
curl -s "https://api.telegram.org/bot$BOT_TOKEN/getWebhookInfo" | jq '.result | {url, pending_update_count}'
```

Expected: `url` ends with `/ferris` and `pending_update_count` is `0`.

> Tip: `WEBHOOK_SECRET` should be a long random string. Requests without the correct header are rejected (401) by the webhook listener.

---

## Command Modules

All commands are also listed inside the inline help menu. Counts below match the live catalogue.

| Module | Commands | Highlights |
|---|---:|---|
| 🛡 **Moderation** | 38 | `ban` `unban` `kick` `mute` `warn` `warns` `setwarnlimit` `setwarnmode` `tban` `tmute` `restrict` `dban` `sban` `skick` `dwarn` `setlog` `log` `setwarntime` |
| 📝 **Content** | 30 | `save` `get` `notes` `filter` `filters` `stop` `setrules` `rules` `setwelcome` `setwelcomebtn` `setgoodbye` `blsticker` `cleanservice` `setbio` `info` |
| 🔒 **Protection** | 24 | `lock` `unlock` `locks` `addblacklist` `blacklists` `setflood` `flood` `captcha` `captchamode` `captchatime` `captchaaction` `automod` `antiraid` `raidtime` |
| ⚙️ **Admin** | 36 | `pin` `unpin` `purge` `del` `disable` `enable` `disabled` `adminlist` `invitelink` `setgtitle` `promote` `demote` `title` `admincache` `permissions` `broadcast` |
| 🌐 **Federation** | 30 | `newfed` `joinfed` `leavefed` `fedinfo` `fban` `unfban` `fbanlist` `gban` `ungban` `fedpromote` `fedsubs` `subfed` `quietfed` |
| 🧰 **Extra** | 66 | `report` `reports` `afk` `reactions` `connect` `stats` `about` `commands` `approve` `approved` `digest` `nightmode` `probation` `spamfilter` `spamsamples` `top` `rank` `poll` `purgeuser` `greet` `backup` `timezone` |
| 🏠 **Core** | 5 | `start` `ping` `id` `help` `lang` |

**Total: 229 commands.** Run `/help` in the group for the interactive, button-based reference.

---

## Inline Help Menu

`/start` and `/help` both open the menu:

1. **Home** — module buttons with command counts (`🛡 Moderation`, `📝 Content`, ...)
2. **Module page** — paginated command buttons (24 per page) with `‹ Prev` / `Next ›`
3. **Command card** — tap a command to get a hand-written description, `How to use`, `Example`, and contextual notes
4. **Navigation** — `◀ Back`, `🏠 Menu`, `✖ Close`

From chat you can also jump directly:

```
/help moderation
/help ban
```

The menu is driven entirely by Telegram callback queries (`help:*`, `cmd:*`), so browsing works without typing a single `/` command.

---

## Testing

```bash
# Format, lint, tests (needs local PG + Redis)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
DATABASE_URL='postgres://ferris:PASSWORD@127.0.0.1:55432/ferris_rs?sslmode=disable' \
REDIS_TEST_URL='redis://127.0.0.1:56379' \
cargo test --workspace
```

Handler flows were also exercised end-to-end with a local mock Bot API server (`TELOXIDE_API_URL`) so commands can be tested without hitting Telegram.

## Docker & CI

Full stack with Docker:

```bash
cp .env.example .env    # set BOT_TOKEN, OWNER_ID, ...
docker compose up -d --build
docker compose logs -f bot
```

`docker compose` starts PostgreSQL 16, Redis 7, and the bot (built from `Dockerfile`). The compose file overrides `DATABASE_URL` and `REDIS_ADDRESS` to point at the service names.

CI (`.github/workflows/ci.yml`) runs on every push/PR against Postgres + Redis service containers:

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

## Useful Examples

**Moderation**

```
/ban 123456789 spam                      # ban by ID with reason
/warn @username spam                     # warn by username
/tban 123456789 1d advertising           # temp ban for 1 day
/mute 123456789 1h flooding              # temp mute for 1 hour
/setwarnlimit 3                          # 3 warnings then action
/setwarnmode kick                        # action on hitting the limit
/setflood 5 10                           # 5 messages / 10s triggers flood
```

**Content**

```
/save rules Never spam                    # save a note
/get rules                                # fetch it
/filter hello Hi there!                   # auto-reply to "hello"
/setrules Be nice, no spam                # group rules
/lock media                               # block media in the group
/addblacklist badword delete              # delete messages with "badword"
```

**Admin**

```
/pin                                      # reply to a message, then /pin
/purge                                    # reply to the first message to keep
/disable save                             # disable a command in this chat
/disabled                                 # list disabled commands
/admincache                               # refresh cached admin list
/permissions                              # view chat permissions
```

**Federation**

```
/newfed MyFederation                      # create a federation
/joinfed <fed_id>                         # attach this chat
/fban 123456789 spam across fed           # ban in every chat of the fed
/unfban 123456789                         # lift the fed ban
/fbanlist                                 # list fed bans
```

**Core & help**

```
/start                                    # open inline menu
/help moderation                          # jump to a module
/help ban                                 # jump to a command card
/lang id                                  # switch to Indonesian
/ping                                     # check bot latency
```

---

## Internal Architecture

```
Telegram update
   │
   ▼
teloxide dispatcher ──► schema()  (crates/bot/src/lib.rs)
   │                     ├─ command branch (filter_command + /disable check)
   │                     ├─ text watcher  (cmd_protect::on_text)
   │                     │     ├─ AFK / brb, gban enforcement
   │                     │     ├─ antispam (rate limit, samples, heuristics, spam db)
   │                     │     ├─ locks, blacklist, antiflood, filters, notes, reactions
   │                     │     └─ @admin report trigger
   │                     ├─ join / leave / sticker handlers
   │                     └─ callback branch (captcha verify, help menu)
   │
   ▼
json_handler ──► command handlers (cmd_mod, cmd_content, cmd_protect, ...)
   │
   ├─► ferris-db      (SQLx pool, repositories, migrations)
   ├─► ferris-cache   (Redis read-through, admin cache, run types)
   └─► ferris-core    (Config from env, tracing setup)
```

- `ferris-app` boots config → PostgreSQL (optional auto-migrate) → Redis → HTTP server → dispatcher (polling or webhook).
- Every command passes the `/disable` check only for group chats; the handler itself calls `util::admin_guard` for permission checks.
- Antispam state: sliding-window rate limiter and spam-db verdict cache live in memory; rules/samples live in Postgres.
- Errors in handlers are logged by teloxide's error handler; no panics in handler paths.

## Internationalization

- Locale files: `locales/{en,id}/<module>.ftl` (Fluent), eight groups per language.
- Embedded at compile time with `include_str!` — the binary needs no locale files at runtime.
- API: `i18n::t(lang, key)`, `i18n::tf(lang, key, &[args])` for positional `{0}` placeholders (mapped to Fluent `{$a0}`), and `i18n::tfn(lang, key, &[("name", value)])` for named placeholders.
- Chat language is cached for 120 seconds; `/lang` clears the cache entry.
- Missing keys fall back to English and then to the key itself.

## Contributing

1. Fork and branch off `main`.
2. Run the quality gates before opening a PR:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace   # needs DATABASE_URL and REDIS_TEST_URL
```

3. Add new commands in the `Command` enum + a branch in `schema()`, and register the command in `help_catalog.rs` so it appears in the inline help menu.
4. Keep secrets out of commits; `.env` stays ignored.
5. For user-facing text, add the key to both `locales/en` and `locales/id` FTL files.

## Notes & Known Limits

- Warn expiry and automatic warn-expiry enforcement are stored in settings; expiry is not yet actively enforced on every message.
- Captcha verification state is kept in memory — pending captchas reset when the process restarts.
- Target resolution: numeric user ID or reply; `@username` is resolved from the `users` table (not via `getChat`).
- Antiflood uses a fixed 5-second window and deletes the offending message by default.
- Some helper commands are still unimplemented: `github`, `runs`, `tell`, `tr`, `ud`, `wiki`, `zombies`, `reset`, `importfbans`, `anonadmin`, `recurring`.
- Inline help descriptions are English in both locales; UI labels follow the selected locale.

---

## Acknowledgements

This project draws inspiration from:

- [Alita_Robot](https://github.com/divkix/Alita_Robot) — Go
- [EmiliaHikari](https://github.com/AyraHikari/EmiliaHikari) — Python
- [tg_bot](https://github.com/SaitamaRobot/tgbot) — Python

## License

Copyright © 2026 anythinganywantanywere
