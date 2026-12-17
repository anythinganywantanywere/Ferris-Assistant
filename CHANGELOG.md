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
