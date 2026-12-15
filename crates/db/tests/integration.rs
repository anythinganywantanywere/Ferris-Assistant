//! Integration tests against a real PostgreSQL (the project schema via migrations).
//! Skipped when DATABASE_URL is not set.

use ferris_db::repo;
use ferris_db::{connect, run_migrations};

#[tokio::test]
async fn migrations_and_repositories_work() {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("DATABASE_URL not set; skipping db integration test");
        return;
    };
    let pool = connect(&url).await.expect("connect");
    run_migrations(&pool).await.expect("migrations");

    let base = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let user_id = 9_000_000_000 + (base % 1_000_000);
    let chat_id = -9_000_000_000_000i64 - (base % 1_000_000);

    // users
    repo::users::upsert(&pool, user_id, Some("tester"), Some("Tester"))
        .await
        .unwrap();
    let user = repo::users::get(&pool, user_id).await.unwrap().unwrap();
    assert_eq!(user.username.as_deref(), Some("tester"));
    repo::users::set_language(&pool, user_id, "id")
        .await
        .unwrap();
    assert_eq!(
        repo::users::get(&pool, user_id)
            .await
            .unwrap()
            .unwrap()
            .language
            .as_deref(),
        Some("id")
    );

    // chats
    repo::chats::upsert(&pool, chat_id, Some("Test Group"))
        .await
        .unwrap();
    assert!(repo::chats::get(&pool, chat_id).await.unwrap().is_some());
    repo::chats::set_language(&pool, chat_id, "id")
        .await
        .unwrap();

    // notes
    repo::notes::save(&pool, chat_id, "hello", "world")
        .await
        .unwrap();
    assert_eq!(
        repo::notes::get(&pool, chat_id, "hello")
            .await
            .unwrap()
            .unwrap()
            .note_content
            .as_deref(),
        Some("world")
    );
    assert_eq!(repo::notes::list(&pool, chat_id).await.unwrap().len(), 1);
    assert!(repo::notes::delete(&pool, chat_id, "hello").await.unwrap());
    assert!(
        repo::notes::get(&pool, chat_id, "hello")
            .await
            .unwrap()
            .is_none()
    );

    // filters
    repo::filters::save(&pool, chat_id, "ping", "pong")
        .await
        .unwrap();
    assert!(
        repo::filters::get(&pool, chat_id, "PING")
            .await
            .unwrap()
            .is_some()
    );
    assert!(repo::filters::delete(&pool, chat_id, "ping").await.unwrap());

    // rules
    repo::rules::set(&pool, chat_id, "be nice").await.unwrap();
    assert_eq!(
        repo::rules::get(&pool, chat_id)
            .await
            .unwrap()
            .unwrap()
            .rules
            .as_deref(),
        Some("be nice")
    );
    repo::rules::clear(&pool, chat_id).await.unwrap();

    // warn settings + warn users
    repo::warns::set_limit(&pool, chat_id, 4).await.unwrap();
    repo::warns::set_mode(&pool, chat_id, "ban").await.unwrap();
    let ws = repo::warns::settings(&pool, chat_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ws.warn_limit, Some(4));
    assert_eq!(ws.warn_mode.as_deref(), Some("ban"));
    assert_eq!(
        repo::warns::add(
            &pool,
            chat_id,
            user_id,
            serde_json::json!({"reason":"spam"})
        )
        .await
        .unwrap(),
        1
    );
    assert_eq!(
        repo::warns::add(
            &pool,
            chat_id,
            user_id,
            serde_json::json!({"reason":"again"})
        )
        .await
        .unwrap(),
        2
    );
    assert_eq!(
        repo::warns::get_user(&pool, chat_id, user_id)
            .await
            .unwrap()
            .unwrap()
            .num_warns,
        Some(2)
    );
    repo::warns::reset(&pool, chat_id, user_id).await.unwrap();
    assert!(
        repo::warns::get_user(&pool, chat_id, user_id)
            .await
            .unwrap()
            .is_none()
    );

    // locks
    repo::locks::set(&pool, chat_id, "links", true)
        .await
        .unwrap();
    assert!(
        repo::locks::is_locked(&pool, chat_id, "links")
            .await
            .unwrap()
    );
    assert_eq!(
        repo::locks::list_locked(&pool, chat_id)
            .await
            .unwrap()
            .len(),
        1
    );
    repo::locks::set(&pool, chat_id, "links", false)
        .await
        .unwrap();
    assert!(
        !repo::locks::is_locked(&pool, chat_id, "links")
            .await
            .unwrap()
    );

    // blacklists
    repo::blacklists::add(&pool, chat_id, "badword", Some("warn"), None)
        .await
        .unwrap();
    assert_eq!(
        repo::blacklists::list(&pool, chat_id).await.unwrap().len(),
        1
    );
    assert!(
        repo::blacklists::remove(&pool, chat_id, "badword")
            .await
            .unwrap()
    );

    // disable
    repo::disable::set(&pool, chat_id, "ping", true)
        .await
        .unwrap();
    assert!(
        repo::disable::is_disabled(&pool, chat_id, "ping")
            .await
            .unwrap()
    );
    assert_eq!(repo::disable::list(&pool, chat_id).await.unwrap().len(), 1);
    repo::disable::set(&pool, chat_id, "ping", false)
        .await
        .unwrap();
    assert!(
        !repo::disable::is_disabled(&pool, chat_id, "ping")
            .await
            .unwrap()
    );

    // devs
    repo::devs::add(&pool, user_id).await.unwrap();
    let dev = repo::devs::get(&pool, user_id).await.unwrap().unwrap();
    assert_eq!(dev.is_dev, Some(true));
    repo::devs::remove(&pool, user_id).await.unwrap();

    // cleanup rows created by this test
    sqlx::query("DELETE FROM chats WHERE chat_id = $1")
        .bind(chat_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM users WHERE user_id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM warns_settings WHERE chat_id = $1")
        .bind(chat_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM rules WHERE chat_id = $1")
        .bind(chat_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM filters WHERE chat_id = $1")
        .bind(chat_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM notes WHERE chat_id = $1")
        .bind(chat_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM locks WHERE chat_id = $1")
        .bind(chat_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM blacklists WHERE chat_id = $1")
        .bind(chat_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM disable WHERE chat_id = $1")
        .bind(chat_id)
        .execute(&pool)
        .await
        .unwrap();
}
