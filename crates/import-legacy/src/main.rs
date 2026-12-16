//! M10: one-way importer from a legacy bot (SQLAlchemy/PostgreSQL) database
//! into the target schema (users + chats). Read-only on the source.

use anyhow::{Context, Result, anyhow};
use sqlx::postgres::PgPoolOptions;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let source = arg(&args, "--source")
        .or_else(|| std::env::var("LEGACY_DATABASE_URL").ok())
        .ok_or_else(|| {
            anyhow!("usage: ferris-import-legacy --source <legacy_url> [--target <ferris_url>]")
        })?;
    let target = arg(&args, "--target")
        .or_else(|| std::env::var("DATABASE_URL").ok())
        .ok_or_else(|| anyhow!("target url missing (--target or DATABASE_URL)"))?;

    let src = PgPoolOptions::new()
        .max_connections(2)
        .connect(&source)
        .await
        .context("connect source")?;
    let dst = ferris_db::connect(&target)
        .await
        .context("connect target")?;

    let users: Vec<(i64, Option<String>)> =
        sqlx::query_as("SELECT user_id::bigint, username FROM users")
            .fetch_all(&src)
            .await
            .context("read legacy users")?;
    let mut n_users = 0usize;
    for (uid, username) in &users {
        ferris_db::repo::users::upsert(&dst, *uid, username.as_deref(), None).await?;
        n_users += 1;
    }

    let chats: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT chat_id::text, chat_name FROM chats")
            .fetch_all(&src)
            .await
            .context("read legacy chats")?;
    let mut n_chats = 0usize;
    let mut skipped = 0usize;
    for (cid, name) in &chats {
        match cid.trim().parse::<i64>() {
            Ok(id) => {
                ferris_db::repo::chats::upsert(&dst, id, name.as_deref()).await?;
                n_chats += 1;
            }
            Err(_) => skipped += 1,
        }
    }

    println!("imported users={n_users} chats={n_chats} skipped_chats={skipped}");
    Ok(())
}
