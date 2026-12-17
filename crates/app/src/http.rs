//! HTTP endpoints: /health, /ready (active DB + Redis checks) and /metrics
//! in Prometheus text exposition format.

use std::sync::atomic::Ordering;
use std::time::Instant;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Html, Json};
use axum::routing::get;
use ferris_cache::Cache;
use ferris_db::PgPool;
use serde_json::json;

#[derive(Clone)]
pub struct HttpState {
    pub pool: PgPool,
    pub cache: Cache,
    pub start: Instant,
}

pub fn router(state: HttpState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/metrics", get(metrics))
        .route("/stats", get(stats))
        .route("/dashboard", get(dashboard))
        .with_state(state)
}

async fn health(State(st): State<HttpState>) -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "uptime_seconds": st.start.elapsed().as_secs(),
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

async fn ready(State(st): State<HttpState>) -> (StatusCode, Json<serde_json::Value>) {
    let db_ok = sqlx::query("SELECT 1").execute(&st.pool).await.is_ok();
    let redis_ok = st.cache.ping().await;
    let all_ok = db_ok && redis_ok;
    let code = if all_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        code,
        Json(json!({
            "status": if all_ok { "ready" } else { "degraded" },
            "checks": { "database": db_ok, "redis": redis_ok },
        })),
    )
}

async fn metrics(
    State(st): State<HttpState>,
    headers: axum::http::HeaderMap,
) -> Result<String, StatusCode> {
    if let Some(tok) = std::env::var("METRICS_TOKEN")
        .ok()
        .filter(|t| !t.is_empty())
    {
        let provided = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .unwrap_or("");
        if provided != tok {
            return Err(StatusCode::UNAUTHORIZED);
        }
    }
    let chats: i64 = sqlx::query_as::<_, (i64,)>("SELECT count(*) FROM chats")
        .fetch_one(&st.pool)
        .await
        .map(|r| r.0)
        .unwrap_or(0);
    let users: i64 = sqlx::query_as::<_, (i64,)>("SELECT count(*) FROM users")
        .fetch_one(&st.pool)
        .await
        .map(|r| r.0)
        .unwrap_or(0);
    Ok(render_metrics(RenderInput {
        version: env!("CARGO_PKG_VERSION"),
        by_name: &ferris_bot::command_counts(),
        messages: ferris_bot::MESSAGES_TOTAL.load(Ordering::Relaxed),
        callbacks: ferris_bot::CALLBACKS_TOTAL.load(Ordering::Relaxed),
        flood: ferris_bot::FLOOD_TRIGGERS.load(Ordering::Relaxed),
        gban: ferris_bot::GBAN_ENFORCEMENTS.load(Ordering::Relaxed),
        antispam: ferris_bot::ANTISPAM_HITS.load(Ordering::Relaxed),
        chats,
        users,
    }))
}

pub struct RenderInput<'a> {
    pub version: &'a str,
    pub by_name: &'a [(String, u64)],
    pub messages: u64,
    pub callbacks: u64,
    pub flood: u64,
    pub gban: u64,
    pub antispam: u64,
    pub chats: i64,
    pub users: i64,
}

/// Build the Prometheus text exposition with HELP/TYPE headers.
pub fn render_metrics(i: RenderInput<'_>) -> String {
    let mut out = String::new();
    out.push_str(
        "# HELP ferris_up 1 if the bot process is running\n# TYPE ferris_up gauge\nferris_up 1\n",
    );
    out.push_str(&format!(
        "# HELP ferris_build_info Build information\n# TYPE ferris_build_info gauge\nferris_build_info{{version=\"{}\"}} 1\n",
        i.version
    ));
    out.push_str("# HELP ferris_commands_total Commands processed, by command name\n# TYPE ferris_commands_total counter\n");
    for (name, n) in i.by_name {
        out.push_str(&format!(
            "ferris_commands_total{{command=\"{name}\"}} {n}\n"
        ));
    }
    out.push_str(&format!(
        "# HELP ferris_messages_total Group messages processed\n# TYPE ferris_messages_total counter\nferris_messages_total {}\n",
        i.messages
    ));
    out.push_str(&format!(
        "# HELP ferris_callbacks_total Callback queries processed\n# TYPE ferris_callbacks_total counter\nferris_callbacks_total {}\n",
        i.callbacks
    ));
    out.push_str(&format!(
        "# HELP ferris_flood_triggers_total Antiflood triggers\n# TYPE ferris_flood_triggers_total counter\nferris_flood_triggers_total {}\n",
        i.flood
    ));
    out.push_str(&format!(
        "# HELP ferris_gban_enforcements_total Global ban enforcements\n# TYPE ferris_gban_enforcements_total counter\nferris_gban_enforcements_total {}\n",
        i.gban
    ));
    out.push_str(&format!(
        "# HELP ferris_antispam_hits_total Antispam hits\n# TYPE ferris_antispam_hits_total counter\nferris_antispam_hits_total {}\n",
        i.antispam
    ));
    out.push_str(&format!(
        "# HELP ferris_chats_active Known chats\n# TYPE ferris_chats_active gauge\nferris_chats_active {}\n",
        i.chats
    ));
    out.push_str(&format!(
        "# HELP ferris_users_active Known users\n# TYPE ferris_users_active gauge\nferris_users_active {}\n",
        i.users
    ));
    out
}

pub fn spawn(port: u16, state: HttpState) {
    tokio::spawn(async move {
        match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
            Ok(listener) => {
                tracing::info!(port, "http server listening (/health, /ready, /metrics)");
                if let Err(err) = axum::serve(listener, router(state)).await {
                    tracing::error!(%err, "http server error");
                }
            }
            Err(err) => tracing::error!(%err, port, "http bind failed"),
        }
    });
}

/// True for Telegram's published address ranges (149.154.160.0/20, 91.108.4.0/22, IPv6).
pub fn ip_allowed(ip: &str) -> bool {
    if ip.starts_with("2001:67c:4e8:") {
        return true;
    }
    let o: Vec<u8> = ip.split('.').filter_map(|x| x.parse().ok()).collect();
    if o.len() != 4 {
        return false;
    }
    let (a, b, c) = (o[0], o[1], o[2]);
    (a == 149 && b == 154 && (160..=175).contains(&c))
        || (a == 91
            && b == 108
            && ((4..=7).contains(&c) || (8..=11).contains(&c) || (56..=59).contains(&c)))
}

/// Middleware: accept webhook POSTs only from Telegram address ranges.
pub async fn telegram_guard(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let ip = {
        let hdr = |n: &str| {
            req.headers()
                .get(n)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        let cf = hdr("cf-connecting-ip").unwrap_or_default();
        if !cf.is_empty() {
            cf
        } else {
            hdr("x-forwarded-for")
                .unwrap_or_default()
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        }
    };
    if ip_allowed(&ip) {
        return next.run(req).await;
    }
    let mut resp = axum::response::Response::new(axum::body::Body::empty());
    *resp.status_mut() = axum::http::StatusCode::FORBIDDEN;
    resp
}

/// Machine-readable counters for dashboards and uptime checks.
async fn stats(State(st): State<HttpState>) -> Json<serde_json::Value> {
    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&st.pool)
        .await
        .unwrap_or(0);
    let chats: i64 = sqlx::query_scalar("SELECT count(*) FROM chats")
        .fetch_one(&st.pool)
        .await
        .unwrap_or(0);
    let messages_today: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(messages),0)::bigint FROM chat_daily_stats \
         WHERE day = to_char(CURRENT_DATE,'YYYY-MM-DD')",
    )
    .fetch_one(&st.pool)
    .await
    .unwrap_or(0);
    let commands: Vec<serde_json::Value> = ferris_bot::command_counts()
        .into_iter()
        .take(20)
        .map(|(name, n)| json!({"command": name, "count": n}))
        .collect();
    Json(json!({
        "status": "ok",
        "uptime_seconds": st.start.elapsed().as_secs(),
        "version": env!("CARGO_PKG_VERSION"),
        "users": users,
        "chats": chats,
        "messages_today": messages_today,
        "commands": commands,
    }))
}

/// Tiny read-only overview page.
async fn dashboard(State(st): State<HttpState>) -> Html<String> {
    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&st.pool)
        .await
        .unwrap_or(0);
    let chats: i64 = sqlx::query_scalar("SELECT count(*) FROM chats")
        .fetch_one(&st.pool)
        .await
        .unwrap_or(0);
    let messages_today: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(messages),0)::bigint FROM chat_daily_stats \
         WHERE day = to_char(CURRENT_DATE,'YYYY-MM-DD')",
    )
    .fetch_one(&st.pool)
    .await
    .unwrap_or(0);
    let uptime = st.start.elapsed().as_secs();
    Html(format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Ferris Assistant</title>\
         <style>body{{font-family:system-ui,sans-serif;margin:2rem;background:#0f1115;color:#e6e6e6}}\
         h1{{font-size:1.4rem}}table{{border-collapse:collapse}}td{{padding:.3rem 1rem .3rem 0}}\
         .k{{color:#8b949e}}</style></head><body>\
         <h1>Ferris Assistant</h1>\
         <table>\
         <tr><td class=\"k\">uptime</td><td>{uptime}s</td></tr>\
         <tr><td class=\"k\">users</td><td>{users}</td></tr>\
         <tr><td class=\"k\">chats</td><td>{chats}</td></tr>\
         <tr><td class=\"k\">messages today</td><td>{messages_today}</td></tr>\
         </table>\
         <p class=\"k\">JSON: <a href=\"/stats\">/stats</a> · metrics: <a href=\"/metrics\">/metrics</a></p>\
         </body></html>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_ips_are_allow_listed() {
        assert!(ip_allowed("149.154.167.220"));
        assert!(ip_allowed("91.108.56.1"));
        assert!(ip_allowed("2001:67c:4e8::1"));
        assert!(!ip_allowed("149.154.1.1"));
        assert!(!ip_allowed("1.2.3.4"));
        assert!(!ip_allowed(""));
    }

    #[test]
    fn metrics_have_help_type_and_labels() {
        let by = vec![("ban".to_string(), 3u64), ("help".to_string(), 1u64)];
        let out = render_metrics(RenderInput {
            version: "0.1.0",
            by_name: &by,
            messages: 10,
            callbacks: 2,
            flood: 1,
            gban: 1,
            antispam: 4,
            chats: 5,
            users: 9,
        });
        assert!(out.contains("# TYPE ferris_commands_total counter"));
        assert!(out.contains("ferris_commands_total{command=\"ban\"} 3"));
        assert!(out.contains("ferris_messages_total 10"));
        assert!(out.contains("ferris_callbacks_total 2"));
        assert!(out.contains("ferris_flood_triggers_total 1"));
        assert!(out.contains("ferris_gban_enforcements_total 1"));
        assert!(out.contains("ferris_antispam_hits_total 4"));
        assert!(out.contains("ferris_chats_active 5"));
        assert!(!out.contains("stage="));
    }
}
