//! End-to-end handler tests against an in-process mock Telegram Bot API.
//!
//! The mock answers the handful of Bot API methods the handlers call and
//! records every request, so a test can assert what actually went out on the
//! wire (text, inline keyboard, delete calls) instead of only the DB side.
//! Skipped when `DATABASE_URL` is not set, like the other integration tests.
//!
//! Every test uses its own chat id: `cargo test` runs them concurrently and
//! they share one database and one Redis admin cache.

use std::sync::{Arc, Mutex};

use axum::extract::{Request, State};
use axum::response::IntoResponse;
use axum::{Json, Router};
use ferris_bot::state::BotState;
use ferris_bot::{cmd_content, cmd_protect};
use ferris_cache::Cache;
use ferris_core::Config;
use ferris_db::repo;
use serde_json::{Value, json};
use teloxide::prelude::*;
use teloxide::types::{CallbackQuery, Message};

const BOT_TOKEN: &str = "123456:TESTTOKEN";
const BASE_CHAT_ID: i64 = -1001234567890;
const MEMBER_ID: i64 = 999002;
const ADMIN_ID: i64 = 777001;

type Calls = Arc<Mutex<Vec<(String, Value)>>>;

fn user_json(id: i64, name: &str) -> Value {
    json!({"id": id, "is_bot": false, "first_name": name})
}

fn chat_json(chat_id: i64) -> Value {
    json!({"id": chat_id, "type": "supergroup", "title": "Mock Group"})
}

fn admin_member_json() -> Value {
    json!({
        "status": "administrator",
        "user": user_json(ADMIN_ID, "Admin"),
        "can_be_edited": false,
        "is_anonymous": false,
        "can_manage_chat": true,
        "can_delete_messages": true,
        "can_manage_video_chats": true,
        "can_restrict_members": true,
        "can_promote_members": true,
        "can_change_info": true,
        "can_invite_users": true,
        "can_post_stories": true,
        "can_edit_stories": true,
        "can_delete_stories": true
    })
}

fn member_json() -> Value {
    json!({"status": "member", "user": user_json(MEMBER_ID, "Member")})
}

fn message_json(chat_id: i64, id: i64, text: &str) -> Value {
    json!({
        "message_id": id,
        "date": 1_700_000_000,
        "chat": chat_json(chat_id),
        "from": user_json(MEMBER_ID, "Member"),
        "text": text
    })
}

async fn api(State(calls): State<Calls>, req: Request) -> impl IntoResponse {
    let path = req.uri().path().to_string();
    let method = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    let body: Value = axum::body::to_bytes(req.into_body(), 1 << 20)
        .await
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let next_id = {
        let mut guard = calls.lock().unwrap();
        guard.push((method.clone(), body.clone()));
        900 + guard.len() as i64
    };
    let chat = body
        .get("chat_id")
        .and_then(|v| v.as_i64())
        .map(chat_json)
        .unwrap_or_else(|| chat_json(BASE_CHAT_ID));
    let result = match method.as_str() {
        "getme" => json!({
            "id": 9124731986u64,
            "is_bot": true,
            "first_name": "MockBot",
            "username": "mock_bot",
            "can_join_groups": true,
            "can_read_all_group_messages": false,
            "supports_inline_queries": false,
            "has_main_web_app": false
        }),
        "getchatmember" => {
            if body.get("user_id").and_then(|v| v.as_i64()) == Some(ADMIN_ID) {
                admin_member_json()
            } else {
                member_json()
            }
        }
        "getchatadministrators" => json!([admin_member_json()]),
        "getchat" => json!({
            "id": chat.get("id").cloned().unwrap_or(Value::Null),
            "type": "supergroup",
            "title": "Mock Group",
            "accent_color_id": 0,
            "max_reaction_count": 1,
            "has_hidden_members": false,
            "has_visible_history": true,
            "accepted_gift_types": {
                "unlimited_gifts": true,
                "limited_gifts": true,
                "unique_gifts": true,
                "premium_subscription": true
            }
        }),
        "sendmessage" | "editmessagetext" => json!({
            "message_id": next_id,
            "date": 1_700_000_000,
            "chat": chat,
            "text": body.get("text").cloned().unwrap_or(Value::Null)
        }),
        "sendphoto" | "sendvideo" | "sendanimation" | "senddocument" => json!({
            "message_id": next_id,
            "date": 1_700_000_000,
            "chat": chat,
            "caption": body.get("caption").cloned().unwrap_or(Value::Null),
            "photo": [{"file_id": "mock", "file_unique_id": "mocku", "width": 100, "height": 100}]
        }),
        _ => Value::Bool(true),
    };
    Json(json!({"ok": true, "result": result}))
}

async fn start_mock() -> (String, Calls) {
    let calls: Calls = Arc::new(Mutex::new(Vec::new()));
    let app = Router::new().fallback(api).with_state(calls.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), calls)
}

fn test_config() -> Config {
    Config {
        bot_token: BOT_TOKEN.to_string(),
        owner_id: None,
        message_dump: None,
        database_url: None,
        redis_address: "127.0.0.1:56379".to_string(),
        redis_db: 0,
        use_webhooks: false,
        webhook_domain: None,
        webhook_secret: None,
        http_port: 0,
        enabled_locales: vec!["en".to_string(), "id".to_string()],
        debug: false,
        drop_pending_updates: false,
        auto_migrate: false,
    }
}

async fn setup(chat_id: i64) -> Option<(Bot, BotState, Calls)> {
    let url = std::env::var("DATABASE_URL").ok()?;
    let pool = ferris_db::connect(&url).await.expect("connect");
    ferris_db::run_migrations(&pool).await.expect("migrations");
    let redis =
        std::env::var("REDIS_TEST_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379".to_string());
    let cache = Cache::connect(&redis).await.expect("redis");
    let (mock_url, calls) = start_mock().await;
    let bot = Bot::new(BOT_TOKEN).set_api_url(reqwest::Url::parse(&mock_url).unwrap());
    repo::chats::upsert(&pool, chat_id, Some("Mock Group"))
        .await
        .unwrap();
    repo::users::upsert(&pool, MEMBER_ID, Some("member"), Some("Member"))
        .await
        .unwrap();
    repo::users::upsert(&pool, ADMIN_ID, Some("admin"), Some("Admin"))
        .await
        .unwrap();
    Some((bot, BotState::new(pool, cache, test_config()), calls))
}

fn calls_named(calls: &Calls, name: &str) -> Vec<Value> {
    calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(m, _)| m == name)
        .map(|(_, b)| b.clone())
        .collect()
}

/// Reset the rows the tests touch so reruns start from a known state.
async fn reset(state: &BotState, chat_id: i64) {
    let _ = repo::spam_alerts::clear(&state.pool, chat_id).await;
    let _ = repo::ferris_extra2::spam_samples_clear(&state.pool, chat_id).await;
    let _ = repo::antispam_cfg::set_filter(&state.pool, chat_id, "off", 0.85).await;
    let _ = repo::automod::set(&state.pool, chat_id, "enabled", false).await;
    let _ = repo::greetings::reset_welcome(&state.pool, chat_id).await;
}

#[tokio::test]
async fn welcome_sends_text_placeholders_and_buttons() {
    let chat_id = BASE_CHAT_ID - 1;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    reset(&state, chat_id).await;
    repo::greetings::set_welcome(&state.pool, chat_id, "Hi {name}, welcome to {chat}!")
        .await
        .unwrap();
    repo::greetings::set_buttons(
        &state.pool,
        chat_id,
        "welcome",
        &json!([{"text": "Rules", "url": "https://example.com/rules"}]),
    )
    .await
    .unwrap();

    let update: Message = serde_json::from_value(json!({
        "message_id": 10,
        "date": 1_700_000_000,
        "chat": chat_json(chat_id),
        "from": user_json(MEMBER_ID, "Member"),
        "new_chat_members": [user_json(MEMBER_ID, "Member")]
    }))
    .unwrap();
    cmd_content::on_join(bot, update, state.clone())
        .await
        .unwrap();

    let sent = calls_named(&calls, "sendmessage");
    assert_eq!(sent.len(), 1, "expected one welcome message");
    let text = sent[0].get("text").and_then(|v| v.as_str()).unwrap_or("");
    assert!(text.contains("Hi Member, welcome to Mock Group!"), "{text}");
    let markup = sent[0]
        .get("reply_markup")
        .and_then(|m| m.get("inline_keyboard"))
        .and_then(|k| k.get(0))
        .and_then(|r| r.get(0))
        .expect("inline keyboard");
    assert_eq!(markup.get("text").unwrap(), "Rules");
    assert_eq!(markup.get("url").unwrap(), "https://example.com/rules");
    reset(&state, chat_id).await;
}

#[tokio::test]
async fn antispam_alert_carries_not_spam_button_and_labels_ham() {
    let chat_id = BASE_CHAT_ID - 2;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    reset(&state, chat_id).await;
    repo::antispam_cfg::set_filter(&state.pool, chat_id, "on", 0.5)
        .await
        .unwrap();
    let spam_text = "buy cheap rayban sunglasses at my store now";
    let norm = ferris_bot::antispam::normalize(spam_text);
    repo::antispam_cfg::sample_add(
        &state.pool,
        chat_id,
        "spam",
        spam_text,
        &norm,
        &ferris_bot::antispam::fnv1a_hex(&norm),
        MEMBER_ID,
        0,
    )
    .await
    .unwrap();

    let update: Message = serde_json::from_value(message_json(chat_id, 11, spam_text)).unwrap();
    cmd_protect::on_text(bot.clone(), update, state.clone())
        .await
        .unwrap();

    assert_eq!(calls_named(&calls, "deletemessage").len(), 1);
    let alerts = calls_named(&calls, "sendmessage");
    assert_eq!(alerts.len(), 1, "expected one spam alert");
    let alert_text = alerts[0].get("text").and_then(|v| v.as_str()).unwrap_or("");
    assert!(alert_text.contains("Spam removed"), "{alert_text}");
    let cb = alerts[0]
        .get("reply_markup")
        .and_then(|m| m.get("inline_keyboard"))
        .and_then(|k| k.get(0))
        .and_then(|r| r.get(0))
        .and_then(|b| b.get("callback_data"))
        .and_then(|v| v.as_str())
        .expect("callback data");
    assert!(cb.starts_with("ham:"), "{cb}");

    let alert_id = repo::spam_alerts::latest(&state.pool, chat_id)
        .await
        .unwrap()
        .expect("alert row");

    let q: CallbackQuery = serde_json::from_value(json!({
        "id": "cb1",
        "from": user_json(ADMIN_ID, "Admin"),
        "chat_instance": "ci",
        "message": message_json(chat_id, 900, alert_text),
        "data": format!("ham:{alert_id}")
    }))
    .unwrap();
    cmd_protect::on_ham_callback(bot, q, state.clone())
        .await
        .unwrap();

    let samples = repo::antispam_cfg::samples_list(&state.pool, chat_id, 10)
        .await
        .unwrap();
    assert!(
        samples
            .iter()
            .any(|(_, label, text)| label == "ham" && text == spam_text),
        "ham sample missing: {samples:?}"
    );
    assert!(
        repo::spam_alerts::get(&state.pool, alert_id)
            .await
            .unwrap()
            .is_none()
    );
    reset(&state, chat_id).await;
}

#[tokio::test]
async fn automod_blocks_links_from_new_members() {
    let chat_id = BASE_CHAT_ID - 3;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    reset(&state, chat_id).await;
    repo::automod::set(&state.pool, chat_id, "enabled", true)
        .await
        .unwrap();
    repo::automod::set(&state.pool, chat_id, "block_links", true)
        .await
        .unwrap();
    repo::automod::join_record(&state.pool, chat_id, MEMBER_ID)
        .await
        .unwrap();

    let update: Message = serde_json::from_value(message_json(
        chat_id,
        12,
        "join my channel https://evil.example/x",
    ))
    .unwrap();
    cmd_protect::on_text(bot, update, state.clone())
        .await
        .unwrap();

    assert_eq!(calls_named(&calls, "deletemessage").len(), 1);
    let sent = calls_named(&calls, "sendmessage");
    assert_eq!(sent.len(), 1);
    let text = sent[0].get("text").and_then(|v| v.as_str()).unwrap_or("");
    assert!(text.contains("Links from new members"), "{text}");
    reset(&state, chat_id).await;
}
