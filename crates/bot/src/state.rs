//! Shared bot state injected into handlers via dptree dependencies.

use std::sync::Arc;

use ferris_cache::Cache;
use ferris_core::Config;
use ferris_db::PgPool;

/// Cheap-to-clone handle to shared resources.
#[derive(Clone)]
pub struct BotState {
    pub pool: PgPool,
    pub cache: Cache,
    pub cfg: Arc<Config>,
}

impl BotState {
    pub fn new(pool: PgPool, cache: Cache, cfg: Config) -> Self {
        Self {
            pool,
            cache,
            cfg: Arc::new(cfg),
        }
    }
}
