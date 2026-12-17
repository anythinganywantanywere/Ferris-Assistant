//! ferris-rs bootstrap: config, logging, DB/cache, HTTP endpoints, polling, graceful shutdown.

mod http;
mod tasks;

use std::time::Duration;

use anyhow::Context;
use ferris_core::{Config, logging};
use teloxide::dispatching::Dispatcher;
use teloxide::error_handlers::LoggingErrorHandler;
use teloxide::prelude::*;
use teloxide::update_listeners::Polling;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();

    let cfg = Config::from_env().context("invalid configuration")?;
    logging::init(cfg.debug);
    tracing::info!(?cfg, "configuration loaded");

    if cfg.owner_id.is_none() {
        tracing::warn!("OWNER_ID is not set");
    }
    let database_url = cfg
        .database_url
        .clone()
        .context("DATABASE_URL is required (PostgreSQL)")?;
    let pool = ferris_db::connect(&database_url)
        .await
        .context("PostgreSQL connect failed")?;
    if cfg.auto_migrate {
        ferris_db::run_migrations(&pool)
            .await
            .context("database migrations failed")?;
        tracing::info!("database migrations applied");
    }

    let redis_url = if cfg.redis_address.starts_with("redis://")
        || cfg.redis_address.starts_with("rediss://")
    {
        cfg.redis_address.clone()
    } else {
        format!("redis://{}/{}", cfg.redis_address, cfg.redis_db)
    };
    let cache = ferris_cache::Cache::connect(&redis_url)
        .await
        .context("Redis connect failed")?;
    tracing::info!("database and cache connected");

    let sched_pool = pool.clone();
    let http_state = http::HttpState {
        pool: pool.clone(),
        cache: cache.clone(),
        start: std::time::Instant::now(),
    };
    let state = ferris_bot::BotState::new(pool, cache, cfg.clone());

    let mut bot = Bot::new(cfg.bot_token.clone());
    if let Ok(url) = std::env::var("TELOXIDE_API_URL") {
        let url = reqwest::Url::parse(&url).context("invalid TELOXIDE_API_URL")?;
        bot = bot.set_api_url(url);
    }
    let me = bot.get_me().await.context("Telegram getMe failed")?;
    tracing::info!(id = me.id.0, username = %me.username(), "telegram bot identity");
    ferris_bot::setup::register(&bot).await;

    tasks::spawn(bot.clone(), sched_pool);
    let mut dispatcher = Dispatcher::builder(bot.clone(), ferris_bot::schema())
        .dependencies(dptree::deps![state])
        .build();
    let shutdown_token = dispatcher.shutdown_token();

    tokio::spawn(async move {
        shutdown_signal().await;
        tracing::info!("shutdown signal received");
        if let Ok(shutdown) = shutdown_token.shutdown() {
            let _ = shutdown.await;
            tracing::info!("dispatcher stopped");
        }
    });

    if cfg.use_webhooks {
        let domain = cfg
            .webhook_domain
            .clone()
            .context("WEBHOOK_DOMAIN is required when USE_WEBHOOKS=true")?;
        let url: reqwest::Url = domain.parse().context("invalid WEBHOOK_DOMAIN")?;
        let addr: std::net::SocketAddr = format!("0.0.0.0:{}", cfg.http_port)
            .parse()
            .context("invalid HTTP_PORT")?;
        let mut options = teloxide::update_listeners::webhooks::Options::new(addr, url);
        options.drop_pending_updates = cfg.drop_pending_updates;
        if let Some(secret) = cfg.webhook_secret.clone() {
            options.secret_token = Some(secret);
        }
        let (listener, stop_flag, router) =
            teloxide::update_listeners::webhooks::axum_to_router(bot.clone(), options)
                .await
                .context("Telegram setWebhook failed")?;
        let app = router.merge(http::router(http_state));
        let app = if std::env::var("WEBHOOK_ALLOW_TELEGRAM")
            .is_ok_and(|v| matches!(v.as_str(), "1" | "true" | "TRUE"))
        {
            app.layer(axum::middleware::from_fn(http::telegram_guard))
        } else {
            app
        };
        tokio::spawn(async move {
            match tokio::net::TcpListener::bind(addr).await {
                Ok(tcp) => {
                    tracing::info!(%addr, "webhook + http server listening");
                    if let Err(err) = axum::serve(tcp, app)
                        .with_graceful_shutdown(stop_flag)
                        .await
                    {
                        tracing::error!(%err, "webhook server error");
                    }
                }
                Err(err) => tracing::error!(%err, %addr, "webhook bind failed"),
            }
        });
        tracing::info!("starting webhook mode");
        dispatcher
            .dispatch_with_listener(
                listener,
                LoggingErrorHandler::with_custom_text("webhook listener error"),
            )
            .await;
    } else {
        let mut polling = Polling::builder(bot.clone()).timeout(Duration::from_secs(10));
        if cfg.drop_pending_updates {
            polling = polling.drop_pending_updates();
        }
        let listener = polling.delete_webhook().await.build();
        http::spawn(cfg.http_port, http_state);
        tracing::info!("starting long polling");
        dispatcher
            .dispatch_with_listener(
                listener,
                LoggingErrorHandler::with_custom_text("update listener error"),
            )
            .await;
    }
    tracing::info!("bye");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(%err, "failed to listen for ctrl-c");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(err) => {
                tracing::error!(%err, "failed to listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}
