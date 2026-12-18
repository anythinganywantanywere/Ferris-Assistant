# Status

Snapshot of what is implemented, what is partial and what is intentionally out
of scope. Update this file whenever a feature lands.

## Implemented

- 229 commands across 7 modules, bilingual (en/id) help catalogue with search,
  pagination and per-command cards.
- Moderation: ban/unban/kick/mute/warn (+limits, modes, expiry), temp actions,
  silent variants, ban records, log channels with per-category switches.
- Content: notes and filters (text, photo/video/GIF/file, inline buttons),
  rules (private flag + rules button), welcome/goodbye (media, buttons,
  auto-delete timer), sticker blacklist, service-message cleanup.
- Protection: permission locks (optionally new-members-only), word blacklist
  (plain tokens and `/regex/`), antiflood with a separate media limit, captcha
  (math/text/image, timeout, attempts, failure action, retry button, join-request
  gating), anti-raid, auto-mod for links/forwards with domain allowlist and
  exemptions.
- Antispam: rate limit, spam samples (spam/ham), shared samples, heuristics,
  CAS/lols lookups, review alerts with "Not spam" / "Ban sender" buttons and a
  30 s per-chat throttle, routed to the log channel when configured.
- Federations: create/join/leave, fed bans enforced on join, on join requests and
  on every message (cached), fed admins, subscriptions, fed log channel.
- Community: `/top`, `/rank`, `/poll`, `/purgeuser` (recent messages the bot has
  seen), `/tell`, `/recurring`, AFK, reactions, `/me`/`/bio`.
- Stats: per-chat daily/hourly/member/command counters, `/stats`, daily digest
  with busiest hour and top commands, `/metrics`, `/stats` JSON, `/dashboard`.
- Ops: `/health`, `/ready`, `/metrics`, `/stats`, `/dashboard`, graceful
  shutdown, scheduler advisory lock, weekly backups (`/backup`), `/export` and
  `/import` (JSON document, schema v2).
- Bot API setup at startup: command menu (en + id), short and long description.
- Inline mode handler (`@bot <query>` → command cards).

## Partial / caveats

- **`/purgeuser` only sees messages the bot has processed since it started** —
  Telegram's Bot API cannot list a user's history. The in-memory buffer keeps the
  last 500 messages per chat.
- **Inline mode needs BotFather**: run `/setinline` for the bot, otherwise the
  handler is never called.
- **Command menu shows 100 entries** (Telegram limit per scope); the full 229 are
  in `/help`.
- **Captcha pending counts are in memory** — they reset on restart.
- **`/permapin` re-pins when someone pins another message**; it cannot react to a
  plain unpin because Telegram sends no update for that.
- **Weekly backups require a log channel or fall back to the chat itself.**

## Removed

- Legacy tables from the Python bot that nothing referenced (`stored_messages`,
  `captcha_attempts`, `captcha_muted_users`, `join_request_captchas`,
  `moderation_events`, `probation_members`, `report_auto_mutes`,
  `report_chat_settings`, `warn_entries`, `channels`, `disable_chat_settings`) and the
  unused columns on live tables were dropped in `20261217000400_drop_legacy.sql` /
  `20261217000500_drop_probation_cols.sql`.

## Out of scope

- Deleting a user's full message history (API limitation, see above).
- Payments, inline keyboards with arbitrary callback data from users, web UI
  beyond the read-only dashboard.
- Multi-tenant sharding: one bot token per deployment.
