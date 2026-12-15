//! Configuration loading and validation (single `Config` struct, from env).

use std::fmt;

use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("invalid value for {name}: {value:?} ({reason})")]
    InvalidValue {
        name: &'static str,
        value: String,
        reason: String,
    },
    #[error("missing required environment variable {0}")]
    Missing(&'static str),
    #[error("environment error: {0}")]
    Env(#[from] std::env::VarError),
}

/// Bot configuration loaded from environment variables.
///
/// `Debug` redacts secrets (bot token, webhook secret, database URL).
#[derive(Clone, Deserialize)]
pub struct Config {
    pub bot_token: String,
    pub owner_id: Option<i64>,
    pub message_dump: Option<i64>,
    pub database_url: Option<String>,
    pub redis_address: String,
    pub redis_db: i64,
    pub use_webhooks: bool,
    pub webhook_domain: Option<String>,
    pub webhook_secret: Option<String>,
    pub http_port: u16,
    pub enabled_locales: Vec<String>,
    pub debug: bool,
    pub drop_pending_updates: bool,
    pub auto_migrate: bool,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("bot_token", &"<redacted>")
            .field("owner_id", &self.owner_id)
            .field("message_dump", &self.message_dump)
            .field(
                "database_url",
                &self.database_url.as_ref().map(|_| "<redacted>"),
            )
            .field("redis_address", &self.redis_address)
            .field("redis_db", &self.redis_db)
            .field("use_webhooks", &self.use_webhooks)
            .field("webhook_domain", &self.webhook_domain)
            .field(
                "webhook_secret",
                &self.webhook_secret.as_ref().map(|_| "<redacted>"),
            )
            .field("http_port", &self.http_port)
            .field("enabled_locales", &self.enabled_locales)
            .field("debug", &self.debug)
            .field("drop_pending_updates", &self.drop_pending_updates)
            .field("auto_migrate", &self.auto_migrate)
            .finish()
    }
}

fn opt_nonempty(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

fn parse_bool(name: &'static str, default: bool) -> Result<bool, ConfigError> {
    match opt_nonempty(name) {
        None => Ok(default),
        Some(v) => match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            other => Err(ConfigError::InvalidValue {
                name,
                value: other.to_string(),
                reason: "expected true/false".into(),
            }),
        },
    }
}

fn parse_i64(name: &'static str) -> Result<Option<i64>, ConfigError> {
    match opt_nonempty(name) {
        None => Ok(None),
        Some(v) => v
            .trim()
            .parse::<i64>()
            .map(Some)
            .map_err(|e| ConfigError::InvalidValue {
                name,
                value: v,
                reason: e.to_string(),
            }),
    }
}

fn parse_u16(name: &'static str, default: u16) -> Result<u16, ConfigError> {
    match opt_nonempty(name) {
        None => Ok(default),
        Some(v) => {
            let n = v
                .trim()
                .parse::<u16>()
                .map_err(|e| ConfigError::InvalidValue {
                    name,
                    value: v.clone(),
                    reason: e.to_string(),
                })?;
            if n == 0 {
                return Err(ConfigError::InvalidValue {
                    name,
                    value: v,
                    reason: "must be greater than zero".into(),
                });
            }
            Ok(n)
        }
    }
}

impl Config {
    /// Load from the process environment (call after `dotenvy::dotenv()`).
    pub fn from_env() -> Result<Self, ConfigError> {
        let bot_token = opt_nonempty("BOT_TOKEN").ok_or(ConfigError::Missing("BOT_TOKEN"))?;

        let enabled_locales = opt_nonempty("ENABLED_LOCALES")
            .map(|v| {
                v.split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .filter(|v: &Vec<String>| !v.is_empty())
            .unwrap_or_else(|| vec!["en".to_string()]);

        let cfg = Config {
            bot_token,
            owner_id: parse_i64("OWNER_ID")?,
            message_dump: parse_i64("MESSAGE_DUMP")?,
            database_url: opt_nonempty("DATABASE_URL"),
            redis_address: opt_nonempty("REDIS_ADDRESS")
                .unwrap_or_else(|| "localhost:6379".to_string()),
            redis_db: parse_i64("REDIS_DB")?.unwrap_or(0),
            use_webhooks: parse_bool("USE_WEBHOOKS", false)?,
            webhook_domain: opt_nonempty("WEBHOOK_DOMAIN"),
            webhook_secret: opt_nonempty("WEBHOOK_SECRET"),
            http_port: parse_u16("HTTP_PORT", 8080)?,
            enabled_locales,
            debug: parse_bool("DEBUG", false)?,
            drop_pending_updates: parse_bool("DROP_PENDING_UPDATES", false)?,
            auto_migrate: parse_bool("AUTO_MIGRATE", false)?,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.bot_token.trim().is_empty() {
            return Err(ConfigError::Missing("BOT_TOKEN"));
        }
        if self.use_webhooks {
            if self
                .webhook_domain
                .as_deref()
                .is_none_or(|v| v.trim().is_empty())
            {
                return Err(ConfigError::Missing("WEBHOOK_DOMAIN"));
            }
            if self
                .webhook_secret
                .as_deref()
                .is_none_or(|v| v.trim().is_empty())
            {
                return Err(ConfigError::Missing("WEBHOOK_SECRET"));
            }
        }
        if self.enabled_locales.is_empty() {
            return Err(ConfigError::InvalidValue {
                name: "ENABLED_LOCALES",
                value: String::new(),
                reason: "at least one locale required".into(),
            });
        }
        Ok(())
    }
}
