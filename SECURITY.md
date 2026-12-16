# Security Policy

## Reporting a vulnerability
Please open a private GitHub security advisory or contact the repository owner directly. Do not file public issues for exploitable problems.

## Hardening checklist for self-hosters
- Change the PostgreSQL password and keep database/Redis ports bound to 127.0.0.1 (default in docker-compose.yml).
- Keep `/metrics`, `/health`, `/ready` private to your host or protect them with a reverse proxy / firewall.
- Always set `WEBHOOK_SECRET` in webhook mode; optionally enable `WEBHOOK_ALLOW_TELEGRAM=1` behind Cloudflare Tunnel.
- Set `OWNER_ID` and never commit `.env`.
- Run `cargo audit` after updating dependencies.
