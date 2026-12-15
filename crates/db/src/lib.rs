//! Database layer for ferris-rs (PostgreSQL via sqlx).
//!
//! Schema comes from the bundled migrations in `../../migrations`.

use sqlx::postgres::PgPoolOptions;

pub mod models;
pub mod repo;
pub mod repo_more;

pub use models::*;
pub use sqlx::PgPool;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}

pub async fn connect(url: &str) -> Result<PgPool, DbError> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(url)
        .await?;
    Ok(pool)
}

/// Apply the bundled migrations (plus our bootstrap file and patched files).
pub async fn run_migrations(pool: &PgPool) -> Result<(), DbError> {
    sqlx::migrate!("../../migrations").run(pool).await?;
    Ok(())
}
