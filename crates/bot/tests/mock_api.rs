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

// ---------------------------------------------------------------------------
// Audit-fix coverage: captcha image mode, night mode, stats flush, backup
// round-trip, auto-mod exemptions, alert throttling, join-request f-bans,
// batched joins and the "ban sender" review button.
// ---------------------------------------------------------------------------

fn me_json() -> Value {
    json!({
        "id": 9124731986u64,
        "is_bot": true,
        "first_name": "MockBot",
        "username": "mock_bot",
        "can_join_groups": true,
        "can_read_all_group_messages": false,
        "supports_inline_queries": false,
        "has_main_web_app": false
    })
}

#[tokio::test]
async fn captcha_image_mode_and_long_timeout_are_accepted() {
    let chat_id = BASE_CHAT_ID - 10;
    let Some((_bot, state, _calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::captcha_cfg::set_mode(&state.pool, chat_id, "image")
        .await
        .expect("image mode must pass the check constraint");
    assert_eq!(
        repo::captcha_cfg::get_mode(&state.pool, chat_id)
            .await
            .unwrap()
            .as_deref(),
        Some("image")
    );
    repo::captcha_cfg::set_timeout(&state.pool, chat_id, 120)
        .await
        .expect("timeout up to 600 must be accepted");
    assert_eq!(
        repo::captcha_cfg::get_timeout(&state.pool, chat_id)
            .await
            .unwrap(),
        Some(120)
    );
}

#[tokio::test]
async fn nightmode_and_settings_snapshot_roundtrip() {
    let chat_id = BASE_CHAT_ID - 11;
    let Some((_bot, state, _calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::night_mode::set(&state.pool, chat_id, 22 * 60, 6 * 60, "links,stickers")
        .await
        .unwrap();
    let (on, start, end, locks) = repo::night_mode::get(&state.pool, chat_id)
        .await
        .unwrap()
        .expect("night mode row");
    assert!(on);
    assert_eq!((start, end, locks.as_str()), (1320, 360, "links,stickers"));

    repo::greetings::reset_welcome(&state.pool, chat_id)
        .await
        .unwrap();
    repo::greetings::reset_goodbye(&state.pool, chat_id)
        .await
        .unwrap();
    assert_eq!(
        repo::settings_toggle::toggle(&state.pool, chat_id, "welcome")
            .await
            .unwrap(),
        Some(true)
    );
    let snap = repo::settings_toggle::snapshot(&state.pool, chat_id)
        .await
        .unwrap();
    assert!(snap.welcome);
    assert!(snap.nightmode);
    assert!(!snap.goodbye);
}

#[tokio::test]
async fn stats_flush_persists_message_join_and_command_counts() {
    let chat_id = BASE_CHAT_ID - 12;
    let Some((_bot, state, _calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::chat_stats::clear(&state.pool, chat_id).await.unwrap();
    ferris_bot::stats::message(chat_id, MEMBER_ID);
    repo::chat_stats::clear(&state.pool, chat_id).await.unwrap();
    ferris_bot::stats::message(chat_id, MEMBER_ID);
    ferris_bot::stats::join(chat_id);
    ferris_bot::stats::leave(chat_id);
    ferris_bot::stats::command(chat_id, "ping");
    ferris_bot::stats::flush(&state.pool).await;

    let (messages, joins, leaves) = repo::ferris::chat_stats_today(&state.pool, chat_id)
        .await
        .unwrap();
    assert_eq!((messages, joins, leaves), (2, 1, 1));
    let top = repo::chat_stats::top_commands(&state.pool, chat_id, &ferris_bot::stats::today(), 5)
        .await
        .unwrap();
    assert!(
        top.iter().any(|(cmd, n)| cmd == "ping" && *n == 1),
        "{top:?}"
    );
}

#[tokio::test]
async fn backup_roundtrip_restores_v2_settings() {
    let src = BASE_CHAT_ID - 13;
    let dst = BASE_CHAT_ID - 14;
    let Some((_bot, state, _calls)) = setup(src).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::chats::upsert(&state.pool, dst, Some("Copy"))
        .await
        .unwrap();
    repo::greetings::set_welcome(&state.pool, src, "hello {name}")
        .await
        .unwrap();
    repo::automod::set(&state.pool, src, "enabled", true)
        .await
        .unwrap();
    repo::automod::allow_add(&state.pool, src, "example.com")
        .await
        .unwrap();
    repo::captcha_cfg::set_mode(&state.pool, src, "image")
        .await
        .unwrap();
    repo::antispam_cfg::set_filter(&state.pool, src, "on", 0.7)
        .await
        .unwrap();
    repo::night_mode::set(&state.pool, src, 60, 420, "links")
        .await
        .unwrap();
    repo::ferris_extra2::digest_set(&state.pool, src, Some(true), Some("log"))
        .await
        .unwrap();
    repo::ferris_extra2::probation_set(&state.pool, src, true, 7200)
        .await
        .unwrap();
    repo::ferris_extra2::timezone_set(&state.pool, src, "Asia/Jakarta")
        .await
        .unwrap();

    let backup = ferris_bot::cmd_ferris::build_backup(&state, src)
        .await
        .unwrap();
    assert_eq!(backup.get("version").and_then(|v| v.as_i64()), Some(2));
    let n = ferris_bot::cmd_ferris::apply_backup(&state, dst, &backup)
        .await
        .unwrap();
    assert!(n >= 8, "restored {n} items");

    let g = repo::greetings::get(&state.pool, dst)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(g.welcome_text.as_deref(), Some("hello {name}"));
    let am = repo::automod::get(&state.pool, dst).await.unwrap().unwrap();
    assert!(am.enabled);
    assert_eq!(am.domain_allowlist, vec!["example.com".to_string()]);
    assert_eq!(
        repo::captcha_cfg::get_mode(&state.pool, dst)
            .await
            .unwrap()
            .as_deref(),
        Some("image")
    );
    let (mode, threshold, ..) = repo::antispam_cfg::cfg(&state.pool, dst).await.unwrap();
    assert_eq!(mode, "on");
    assert!((threshold - 0.7).abs() < f64::EPSILON);
    let night = repo::night_mode::get(&state.pool, dst)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((night.1, night.2), (60, 420));
    assert_eq!(
        repo::ferris_extra2::digest_get(&state.pool, dst)
            .await
            .unwrap(),
        (true, "log".to_string())
    );
    assert_eq!(
        repo::ferris_extra2::probation_get(&state.pool, dst)
            .await
            .unwrap(),
        (true, 7200)
    );
    assert_eq!(
        repo::ferris_extra2::timezone_get(&state.pool, dst)
            .await
            .unwrap()
            .as_deref(),
        Some("Asia/Jakarta")
    );
}

#[tokio::test]
async fn automod_exempt_user_is_not_filtered() {
    let chat_id = BASE_CHAT_ID - 15;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::automod::set(&state.pool, chat_id, "enabled", true)
        .await
        .unwrap();
    repo::automod::set(&state.pool, chat_id, "block_links", true)
        .await
        .unwrap();
    repo::automod::join_record(&state.pool, chat_id, MEMBER_ID)
        .await
        .unwrap();
    repo::automod::exempt_add(&state.pool, chat_id, MEMBER_ID, ADMIN_ID)
        .await
        .unwrap();

    let update: Message =
        serde_json::from_value(message_json(chat_id, 20, "https://evil.example/x")).unwrap();
    cmd_protect::on_text(bot.clone(), update, state.clone())
        .await
        .unwrap();
    assert_eq!(
        calls_named(&calls, "deletemessage").len(),
        0,
        "exempt user must not be filtered"
    );

    repo::automod::exempt_remove(&state.pool, chat_id, MEMBER_ID)
        .await
        .unwrap();
    let update: Message =
        serde_json::from_value(message_json(chat_id, 21, "https://evil.example/y")).unwrap();
    cmd_protect::on_text(bot, update, state.clone())
        .await
        .unwrap();
    assert_eq!(calls_named(&calls, "deletemessage").len(), 1);
}

#[tokio::test]
async fn spam_alerts_are_throttled_per_chat() {
    let chat_id = BASE_CHAT_ID - 16;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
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

    for id in [30, 31] {
        let update: Message = serde_json::from_value(message_json(chat_id, id, spam_text)).unwrap();
        cmd_protect::on_text(bot.clone(), update, state.clone())
            .await
            .unwrap();
    }
    assert_eq!(calls_named(&calls, "deletemessage").len(), 2);
    assert_eq!(
        calls_named(&calls, "sendmessage").len(),
        1,
        "only one alert per throttle window"
    );
}

#[tokio::test]
async fn join_request_from_federation_banned_user_is_declined() {
    let chat_id = BASE_CHAT_ID - 17;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let fed = format!("f{}", stamp % 1_000_000_000);
    let owner = ADMIN_ID + 17 + (stamp % 1000) as i64;
    repo::users::upsert(&state.pool, owner, Some("fedowner"), Some("Fed Owner"))
        .await
        .unwrap();
    repo::federations::create(&state.pool, &fed, owner, "Test Fed")
        .await
        .unwrap();
    repo::federations::join_chat(&state.pool, &fed, chat_id)
        .await
        .unwrap();
    repo::federations::ban(&state.pool, &fed, MEMBER_ID, Some("spam"), owner)
        .await
        .unwrap();

    let req: teloxide::types::ChatJoinRequest = serde_json::from_value(json!({
        "chat": chat_json(chat_id),
        "from": user_json(MEMBER_ID, "Member"),
        "user_chat_id": MEMBER_ID,
        "date": 1_700_000_000,
        "bio": null,
        "invite_link": null
    }))
    .unwrap();
    cmd_protect::on_join_request(bot, req, state.clone())
        .await
        .unwrap();
    assert_eq!(calls_named(&calls, "declinechatjoinrequest").len(), 1);
    assert_eq!(calls_named(&calls, "approvechatjoinrequest").len(), 0);
}

#[tokio::test]
async fn batched_join_tracks_every_member() {
    let chat_id = BASE_CHAT_ID - 18;
    let Some((bot, state, _calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let second = MEMBER_ID + 1;
    let update: Message = serde_json::from_value(json!({
        "message_id": 40,
        "date": 1_700_000_000,
        "chat": chat_json(chat_id),
        "from": user_json(MEMBER_ID, "Member"),
        "new_chat_members": [user_json(MEMBER_ID, "Member"), user_json(second, "Second")]
    }))
    .unwrap();
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    cmd_protect::on_join_captcha(bot, update, state.clone(), me)
        .await
        .unwrap();
    assert!(
        repo::automod::is_new_member(&state.pool, chat_id, MEMBER_ID, 7)
            .await
            .unwrap()
    );
    assert!(
        repo::automod::is_new_member(&state.pool, chat_id, second, 7)
            .await
            .unwrap(),
        "second member in the same service message must be tracked too"
    );
}

#[tokio::test]
async fn ham_ban_button_bans_the_sender() {
    let chat_id = BASE_CHAT_ID - 19;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let norm = ferris_bot::antispam::normalize("spam text");
    let alert_id = repo::spam_alerts::add(
        &state.pool,
        chat_id,
        chat_id,
        0,
        "spam text",
        &norm,
        MEMBER_ID,
        "test",
    )
    .await
    .unwrap();
    let q: CallbackQuery = serde_json::from_value(json!({
        "id": "cb2",
        "from": user_json(ADMIN_ID, "Admin"),
        "chat_instance": "ci",
        "message": message_json(chat_id, 900, "alert"),
        "data": format!("ham:ban:{alert_id}")
    }))
    .unwrap();
    cmd_protect::on_ham_callback(bot, q, state.clone())
        .await
        .unwrap();
    let bans = calls_named(&calls, "banchatmember");
    assert_eq!(bans.len(), 1);
    assert_eq!(
        bans[0].get("user_id").and_then(|v| v.as_i64()),
        Some(MEMBER_ID)
    );
    assert!(
        repo::spam_alerts::get(&state.pool, alert_id)
            .await
            .unwrap()
            .is_none()
    );
}

fn admin_message_json(chat_id: i64, id: i64, text: &str) -> Value {
    json!({
        "message_id": id,
        "date": 1_700_000_000,
        "chat": chat_json(chat_id),
        "from": user_json(ADMIN_ID, "Admin"),
        "text": text
    })
}

#[tokio::test]
async fn nightmode_command_sets_window_and_locks() {
    let chat_id = BASE_CHAT_ID - 20;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let update: Message = serde_json::from_value(admin_message_json(
        chat_id,
        50,
        "/nightmode 22:00 06:00 links,stickers",
    ))
    .unwrap();
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    ferris_bot::cmd_extra2::nightmode(bot, update, state.clone(), me)
        .await
        .unwrap();
    let (on, start, end, locks) = repo::night_mode::get(&state.pool, chat_id)
        .await
        .unwrap()
        .expect("row");
    assert!(on);
    assert_eq!((start, end, locks.as_str()), (1320, 360, "links,stickers"));
    let sent = calls_named(&calls, "sendmessage");
    assert!(
        sent.iter().any(|m| m
            .get("text")
            .and_then(|t| t.as_str())
            .is_some_and(|t| t.contains("Night mode"))),
        "{sent:?}"
    );
}

#[tokio::test]
async fn welcomebtn_add_and_remove_roundtrip() {
    let chat_id = BASE_CHAT_ID - 21;
    let Some((bot, state, _calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let add: Message = serde_json::from_value(admin_message_json(
        chat_id,
        51,
        "/welcomebtn add Rules | https://example.com/rules",
    ))
    .unwrap();
    ferris_bot::cmd_content::welcomebtn(bot.clone(), add, state.clone(), me.clone())
        .await
        .unwrap();
    let g = repo::greetings::get(&state.pool, chat_id)
        .await
        .unwrap()
        .expect("greeting row");
    let btns = g.welcome_btns.unwrap();
    assert_eq!(btns.as_array().unwrap().len(), 1);

    let del: Message =
        serde_json::from_value(admin_message_json(chat_id, 52, "/welcomebtn remove 1")).unwrap();
    ferris_bot::cmd_content::welcomebtn(bot, del, state.clone(), me)
        .await
        .unwrap();
    let g = repo::greetings::get(&state.pool, chat_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(g.welcome_btns.unwrap().as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn digest_command_sets_log_destination() {
    let chat_id = BASE_CHAT_ID - 22;
    let Some((bot, state, _calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let on: Message =
        serde_json::from_value(admin_message_json(chat_id, 53, "/digest on")).unwrap();
    ferris_bot::cmd_extra2::digest(bot.clone(), on, state.clone(), me.clone())
        .await
        .unwrap();
    let log: Message =
        serde_json::from_value(admin_message_json(chat_id, 54, "/digest log")).unwrap();
    ferris_bot::cmd_extra2::digest(bot, log, state.clone(), me)
        .await
        .unwrap();
    let (enabled, dest) = repo::ferris_extra2::digest_get(&state.pool, chat_id)
        .await
        .unwrap();
    assert!(enabled);
    assert_eq!(dest, "log");
}
