//! HTTP endpoints: /health, /ready, /metrics (Prometheus text exposition).

use axum::{Router, routing::get};

pub fn router() -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/ready", get(|| async { "ready" }))
        .route("/metrics", get(metrics))
}

async fn metrics() -> String {
    let cmds = ferris_bot::COMMANDS_HANDLED.load(std::sync::atomic::Ordering::Relaxed);
    format!("ferris_up 1\nferris_build{{stage=\"M9\"}} 1\nferris_commands_total {cmds}\n")
}

pub fn spawn(port: u16) {
    tokio::spawn(async move {
        match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
            Ok(listener) => {
                tracing::info!(port, "http server listening (/health, /ready, /metrics)");
                if let Err(err) = axum::serve(listener, router()).await {
                    tracing::error!(%err, "http server error");
                }
            }
            Err(err) => tracing::error!(%err, port, "http bind failed"),
        }
    });
}
