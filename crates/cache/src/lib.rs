//! Redis cache layer for ferris-rs: key builder, TTL constants, read-through
//! loader with in-process single-flight, explicit invalidation.

use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use redis::AsyncCommands;
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::{Mutex, OnceCell};

/// Prefix used by the data cache (`ferris:cache:<module>:<ids...>`).
pub const DATA_CACHE_PREFIX: &str = "ferris:cache:";
/// Default TTL for cached data (30 minutes).
pub const DEFAULT_TTL: Duration = Duration::from_secs(30 * 60);
/// Language cache TTL (1 hour).
pub const LANG_TTL: Duration = Duration::from_secs(60 * 60);

/// Build a data cache key.
pub fn data_key(module: &str, ids: &[&str]) -> String {
    let mut key = String::with_capacity(DATA_CACHE_PREFIX.len() + module.len() + ids.len() * 8);
    key.push_str(DATA_CACHE_PREFIX);
    key.push_str(module);
    for id in ids {
        key.push(':');
        key.push_str(id);
    }
    key
}

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("redis error: {0}")]
    Redis(#[from] redis::RedisError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("loader failed: {0}")]
    Load(String),
}

type Flight = Arc<OnceCell<Result<String, String>>>;

/// Redis-backed cache with single-flight loading.
#[derive(Clone)]
pub struct Cache {
    conn: redis::aio::MultiplexedConnection,
    flights: Arc<Mutex<HashMap<String, Flight>>>,
}

impl Cache {
    pub async fn connect(url: &str) -> Result<Self, CacheError> {
        let client = redis::Client::open(url)?;
        let conn = client.get_multiplexed_async_connection().await?;
        Ok(Self {
            conn,
            flights: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub async fn get_raw(&self, key: &str) -> Result<Option<String>, CacheError> {
        let mut conn = self.conn.clone();
        let value: Option<String> = conn.get(key).await?;
        Ok(value)
    }

    pub async fn set_raw(&self, key: &str, value: &str, ttl: Duration) -> Result<(), CacheError> {
        let mut conn = self.conn.clone();
        let secs = ttl.as_secs().max(1);
        let _: () = conn.set_ex(key, value, secs).await?;
        Ok(())
    }

    /// Redis health probe (`PING`).
    pub async fn ping(&self) -> bool {
        let mut conn = self.conn.clone();
        let res: Result<String, redis::RedisError> =
            redis::cmd("PING").query_async(&mut conn).await;
        res.map(|r| r == "PONG").unwrap_or(false)
    }

    pub async fn invalidate(&self, key: &str) -> Result<(), CacheError> {
        let mut conn = self.conn.clone();
        let _: i64 = conn.del(key).await?;
        Ok(())
    }

    /// Read-through: cache hit → return; miss → load once per key across
    /// concurrent callers, store in Redis with `ttl`, return.
    pub async fn get_or_load<T, F, Fut>(
        &self,
        key: &str,
        ttl: Duration,
        loader: F,
    ) -> Result<T, CacheError>
    where
        T: Serialize + DeserializeOwned,
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, CacheError>>,
    {
        if let Some(raw) = self.get_raw(key).await?
            && let Ok(value) = serde_json::from_str::<T>(&raw)
        {
            return Ok(value);
        }

        let cell = {
            let mut flights = self.flights.lock().await;
            flights
                .entry(key.to_string())
                .or_insert_with(|| Arc::new(OnceCell::new()))
                .clone()
        };

        let outcome = cell
            .get_or_init(|| async move {
                match loader().await {
                    Ok(value) => match serde_json::to_string(&value) {
                        Ok(raw) => {
                            if let Err(err) = self.set_raw(key, &raw, ttl).await {
                                tracing::warn!(key, %err, "cache set failed");
                            }
                            Ok(raw)
                        }
                        Err(err) => Err(err.to_string()),
                    },
                    Err(err) => Err(err.to_string()),
                }
            })
            .await
            .clone();

        self.flights.lock().await.remove(key);

        match outcome {
            Ok(raw) => Ok(serde_json::from_str::<T>(&raw)?),
            Err(err) => Err(CacheError::Load(err)),
        }
    }
}

impl Cache {
    /// Delete all keys matching `prefix*` using SCAN. Returns number removed.
    pub async fn invalidate_prefix(&self, prefix: &str) -> Result<u64, CacheError> {
        let mut conn = self.conn.clone();
        let pattern = format!("{prefix}*");
        let mut cursor: u64 = 0;
        let mut removed = 0u64;
        loop {
            let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(&pattern)
                .arg("COUNT")
                .arg(200)
                .query_async(&mut conn)
                .await?;
            if !keys.is_empty() {
                let n: i64 = conn.del(&keys).await?;
                removed += n.max(0) as u64;
            }
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_ferris_compatible_key() {
        assert_eq!(
            data_key("warnSettings", &["-100123"]),
            "ferris:cache:warnSettings:-100123"
        );
        assert_eq!(
            data_key("notes", &["-100123", "hello"]),
            "ferris:cache:notes:-100123:hello"
        );
    }
}
