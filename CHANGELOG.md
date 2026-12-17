# Changelog

## Unreleased
- 223 commands across 7 modules; help catalog with search and Run buttons
- Captcha math / text / image (PNG) modes with timeout and max-attempts enforcement
- Settings panel, audit log commands, periodic in-memory cache cleanup
- Webhook: strict Telegram CIDR allowlist (`WEBHOOK_ALLOW_TELEGRAM=1`)
- Timezone-aware nightmode, scheduler digest and recurring messages
- Security docs, CI audit + Docker build jobs
- Antispam alerts now carry a "Not spam" button; ham samples are stored per chat, `/spamsamples list` shows ids and `/forgetspam <id>` removes one
- `/logcategories` toggles each audit-log category and the command audit line honours it
- Welcome/goodbye support photo, video, GIF and file greetings plus inline buttons (`/welcomebtn`), with `{name}`/`{chat}` placeholders
- `/automod` blocks links and forwards from new members with a domain allowlist and a configurable new-member window
- Federation bans are enforced when a member joins a chat (own federation and subscribed federations)
- `/settings` exposes every toggle, including welcome, goodbye, captcha, cleaners, pins, rules privacy and greetings cleanup
- Help catalogue is bilingual: Indonesian descriptions for every command, per-chat language
- In-repo mock Bot API integration tests (axum) covering welcome delivery, the antispam alert/ham round-trip and auto-mod link blocking
- Captcha image mode and timeouts up to 600s are actually accepted by the schema now (`/captchamode image`, `/captchatime 120`)
- Batched joins (several members in one service message) are processed member by member, not just the first
- Real chat statistics: messages/joins/leaves and per-command counters are buffered in memory and flushed by the scheduler, so `/stats` and the digest show real numbers
- Daily digest now reports messages, joins/leaves, totals and the busiest commands, and can go to the group or the log channel (`/digest on|off|here|log`)
- `/nightmode` sets the window and lock types (`/nightmode 22:00 06:00 links,stickers`), `/probation` takes a duration
- Auto-mod exemptions (`/automod exempt|unexempt|exemptlist`) and a 30s alert throttle; spam alerts can carry a "Ban sender" button and go to the log channel
- Federation bans are enforced on join requests too, and `/captcha joinreq` keeps auto-approve limited to approved users
- Backup format v2: `/export` sends a JSON document covering greetings media/buttons, auto-mod, captcha, antiflood, logs, spam, timezone, night mode, digest, probation and ephemeral; `/import` reads a document or pasted JSON
- Settings changes are mirrored to the log channel (`settings` category); `/settings` reads every switch in one query and is admin-only
- `/reset` clears the new tables as well; join-log retention and stats cleanup run in the scheduler
