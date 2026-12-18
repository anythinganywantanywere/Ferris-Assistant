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
            let uid = body.get("user_id").and_then(|v| v.as_i64());
            if uid == Some(ADMIN_ID) || uid == Some(9124731986) {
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
        "sendpoll" => json!({
            "message_id": next_id,
            "date": 1_700_000_000,
            "chat": chat,
            "poll": {
                "id": "1",
                "question": body.get("question").cloned().unwrap_or(Value::Null),
                "options": [
                    {"text": "a", "voter_count": 0, "text_entities": null},
                    {"text": "b", "voter_count": 0, "text_entities": null}
                ],
                "total_voter_count": 0,
                "is_closed": false,
                "is_anonymous": true,
                "type": "regular",
                "allows_multiple_answers": false,
                "question_entities": null,
                "correct_option_id": null,
                "explanation": null,
                "explanation_entities": null,
                "open_period": null,
                "close_date": null
            }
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

    let backup = ferris_bot::cmd_ferris::build_backup(&state.pool, src)
        .await
        .unwrap();
    assert_eq!(backup.get("version").and_then(|v| v.as_i64()), Some(2));
    let n = ferris_bot::cmd_ferris::apply_backup(&state.pool, dst, &backup)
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

// ---------------------------------------------------------------------------
// Feature-completion coverage.
// ---------------------------------------------------------------------------

fn photo_message_json(chat_id: i64, id: i64, caption: &str) -> Value {
    json!({
        "message_id": id,
        "date": 1_700_000_000,
        "chat": chat_json(chat_id),
        "from": user_json(MEMBER_ID, "Member"),
        "caption": caption,
        "photo": [{"file_id": "photo-1", "file_unique_id": "u1", "width": 90, "height": 90}]
    })
}

#[tokio::test]
async fn media_note_roundtrip() {
    let chat_id = BASE_CHAT_ID - 30;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let save: Message = serde_json::from_value(json!({
        "message_id": 70,
        "date": 1_700_000_000,
        "chat": chat_json(chat_id),
        "from": user_json(ADMIN_ID, "Admin"),
        "text": "/save pic",
        "reply_to_message": photo_message_json(chat_id, 69, "look at this")
    }))
    .unwrap();
    ferris_bot::cmd_content::save(bot.clone(), save, state.clone(), me)
        .await
        .unwrap();
    let n = repo::notes::get(&state.pool, chat_id, "pic")
        .await
        .unwrap()
        .expect("note");
    assert_eq!(n.file_id.as_deref(), Some("photo-1"));
    assert_eq!(n.note_content.as_deref(), Some("look at this"));

    let get: Message = serde_json::from_value(message_json(chat_id, 71, "/get pic")).unwrap();
    ferris_bot::cmd_content::get(bot, get, state.clone())
        .await
        .unwrap();
    assert_eq!(calls_named(&calls, "sendphoto").len(), 1);
}

#[tokio::test]
async fn filter_with_buttons_replies_with_keyboard() {
    let chat_id = BASE_CHAT_ID - 31;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let add: Message = serde_json::from_value(admin_message_json(
        chat_id,
        72,
        "/filter docs Click here\n[btn] Docs | https://example.com/docs",
    ))
    .unwrap();
    ferris_bot::cmd_content::filter(bot.clone(), add, state.clone(), me)
        .await
        .unwrap();
    let f = repo::filters::get(&state.pool, chat_id, "docs")
        .await
        .unwrap()
        .expect("filter");
    assert!(f.buttons.is_some());

    let update: Message =
        serde_json::from_value(message_json(chat_id, 73, "where are the docs?")).unwrap();
    cmd_protect::on_text(bot, update, state.clone())
        .await
        .unwrap();
    let sent = calls_named(&calls, "sendmessage");
    assert!(sent.iter().any(|m| {
        m.get("reply_markup")
            .and_then(|r| r.get("inline_keyboard"))
            .is_some()
    }));
}

#[tokio::test]
async fn rules_private_and_button() {
    let chat_id = BASE_CHAT_ID - 32;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::rules::set(&state.pool, chat_id, "Be nice.")
        .await
        .unwrap();
    repo::ferris_extra2::rules_set_btn(
        &state.pool,
        chat_id,
        Some("Rules | https://example.com/rules"),
    )
    .await
    .unwrap();
    repo::rules::set_private(&state.pool, chat_id, true)
        .await
        .unwrap();

    let member: Message = serde_json::from_value(message_json(chat_id, 74, "/rules")).unwrap();
    ferris_bot::cmd_content::rules(bot.clone(), member, state.clone())
        .await
        .unwrap();
    let texts: Vec<String> = calls_named(&calls, "sendmessage")
        .iter()
        .filter_map(|m| m.get("text").and_then(|t| t.as_str()).map(str::to_string))
        .collect();
    assert!(texts.iter().any(|t| t.contains("private")), "{texts:?}");

    let admin: Message = serde_json::from_value(admin_message_json(chat_id, 75, "/rules")).unwrap();
    ferris_bot::cmd_content::rules(bot, admin, state.clone())
        .await
        .unwrap();
    let last = calls_named(&calls, "sendmessage").pop().unwrap();
    assert_eq!(last.get("text").and_then(|t| t.as_str()), Some("Be nice."));
    assert!(last.get("reply_markup").is_some());
}

#[tokio::test]
async fn report_buttons_ban_and_close() {
    let chat_id = BASE_CHAT_ID - 33;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let id = repo::reports::create(
        &state.pool,
        chat_id,
        MEMBER_ID,
        500 + stamp % 100_000,
        ADMIN_ID,
        "spam",
    )
    .await
    .unwrap();
    let q: CallbackQuery = serde_json::from_value(json!({
        "id": "cb3",
        "from": user_json(ADMIN_ID, "Admin"),
        "chat_instance": "ci",
        "message": message_json(chat_id, 76, "report"),
        "data": format!("rep:ban:{id}")
    }))
    .unwrap();
    ferris_bot::cmd_misc::on_report_callback(bot, q, state.clone())
        .await
        .unwrap();
    assert_eq!(calls_named(&calls, "banchatmember").len(), 1);
    let (_, _, status) = repo::reports::get(&state.pool, id).await.unwrap().unwrap();
    assert_eq!(status, "banned");
}

#[tokio::test]
async fn permapin_is_restored_when_another_message_is_pinned() {
    let chat_id = BASE_CHAT_ID - 34;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::permapins::add(&state.pool, chat_id, 111)
        .await
        .unwrap();
    let update: Message = serde_json::from_value(json!({
        "message_id": 77,
        "date": 1_700_000_000,
        "chat": chat_json(chat_id),
        "from": user_json(ADMIN_ID, "Admin"),
        "pinned_message": message_json(chat_id, 999, "other")
    }))
    .unwrap();
    ferris_bot::cmd_misc::on_pin_change(bot, update, state.clone())
        .await
        .unwrap();
    let pins = calls_named(&calls, "pinchatmessage");
    assert_eq!(pins.len(), 1);
    assert_eq!(
        pins[0].get("message_id").and_then(|v| v.as_i64()),
        Some(111)
    );
}

#[tokio::test]
async fn top_and_rank_use_member_stats() {
    let chat_id = BASE_CHAT_ID - 35;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let day = ferris_bot::stats::today();
    repo::chat_stats::clear(&state.pool, chat_id).await.unwrap();
    repo::chat_stats::bump_member(&state.pool, chat_id, &day, MEMBER_ID, 7)
        .await
        .unwrap();
    repo::chat_stats::bump_member(&state.pool, chat_id, &day, ADMIN_ID, 3)
        .await
        .unwrap();
    let top: Message = serde_json::from_value(message_json(chat_id, 78, "/top")).unwrap();
    ferris_bot::cmd_community::top(bot.clone(), top, state.clone())
        .await
        .unwrap();
    let text = calls_named(&calls, "sendmessage")[0]
        .get("text")
        .and_then(|t| t.as_str())
        .unwrap_or("")
        .to_string();
    assert!(text.contains("Member"), "{text}");
    assert!(text.contains('7'));

    let rank: Message = serde_json::from_value(message_json(chat_id, 79, "/rank")).unwrap();
    ferris_bot::cmd_community::rank(bot, rank, state.clone())
        .await
        .unwrap();
    let rank_text = calls_named(&calls, "sendmessage").pop().unwrap();
    let rank_text = rank_text.get("text").and_then(|t| t.as_str()).unwrap_or("");
    assert!(rank_text.contains("#1"), "{rank_text}");
}

#[tokio::test]
async fn poll_command_creates_a_poll() {
    let chat_id = BASE_CHAT_ID - 36;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let update: Message = serde_json::from_value(admin_message_json(
        chat_id,
        80,
        "/poll Best day? | Friday | Saturday",
    ))
    .unwrap();
    ferris_bot::cmd_community::poll(bot, update, state.clone(), me)
        .await
        .unwrap();
    let polls = calls_named(&calls, "sendpoll");
    assert_eq!(polls.len(), 1);
    assert_eq!(
        polls[0].get("question").and_then(|q| q.as_str()),
        Some("Best day?")
    );
}

#[tokio::test]
async fn purgeuser_deletes_recent_messages() {
    let chat_id = BASE_CHAT_ID - 37;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    ferris_bot::msglog::record(chat_id, MEMBER_ID, 101);
    ferris_bot::msglog::record(chat_id, MEMBER_ID, 102);
    ferris_bot::msglog::record(chat_id, ADMIN_ID, 103);
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let update: Message = serde_json::from_value(admin_message_json(
        chat_id,
        81,
        &format!("/purgeuser {MEMBER_ID} 10"),
    ))
    .unwrap();
    ferris_bot::cmd_community::purgeuser(bot, update, state.clone(), me)
        .await
        .unwrap();
    let deletes = calls_named(&calls, "deletemessage");
    assert_eq!(deletes.len(), 2);
    let ids: Vec<i64> = deletes
        .iter()
        .filter_map(|d| d.get("message_id").and_then(|v| v.as_i64()))
        .collect();
    assert!(ids.contains(&101) && ids.contains(&102));
    ferris_bot::msglog::clear(chat_id);
}

#[tokio::test]
async fn greet_timer_sets_auto_delete() {
    let chat_id = BASE_CHAT_ID - 38;
    let Some((bot, state, _calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let update: Message =
        serde_json::from_value(admin_message_json(chat_id, 82, "/greet welcome timer 5m")).unwrap();
    ferris_bot::cmd_community::greet(bot, update, state.clone(), me)
        .await
        .unwrap();
    assert_eq!(
        repo::greetings::delete_after(&state.pool, chat_id, "welcome")
            .await
            .unwrap(),
        300
    );
}

#[tokio::test]
async fn backup_command_sends_document() {
    let chat_id = BASE_CHAT_ID - 39;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let update: Message =
        serde_json::from_value(admin_message_json(chat_id, 83, "/backup now")).unwrap();
    ferris_bot::cmd_community::backup(bot, update, state.clone(), me)
        .await
        .unwrap();
    assert_eq!(calls_named(&calls, "senddocument").len(), 1);
}

#[tokio::test]
async fn blacklist_regex_blocks_matching_text() {
    let chat_id = BASE_CHAT_ID - 40;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::blacklists::add(&state.pool, chat_id, "/bad\\s?word/", None, None)
        .await
        .unwrap();
    let update: Message =
        serde_json::from_value(message_json(chat_id, 84, "this is bad word indeed")).unwrap();
    cmd_protect::on_text(bot, update, state.clone())
        .await
        .unwrap();
    assert_eq!(calls_named(&calls, "deletemessage").len(), 1);
}

#[tokio::test]
async fn new_member_only_lock_skips_established_members() {
    let chat_id = BASE_CHAT_ID - 41;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::automod::clear_join_log(&state.pool, chat_id)
        .await
        .unwrap();
    repo::locks::set_new_only(&state.pool, chat_id, "links", true)
        .await
        .unwrap();
    let old: Message = serde_json::from_value(json!({
        "message_id": 85,
        "date": 1_700_000_000,
        "chat": chat_json(chat_id),
        "from": user_json(MEMBER_ID, "Member"),
        "text": "https://example.com",
        "entities": [{"type": "url", "offset": 0, "length": 19}]
    }))
    .unwrap();
    cmd_protect::on_text(bot.clone(), old, state.clone())
        .await
        .unwrap();
    assert_eq!(calls_named(&calls, "deletemessage").len(), 0);

    repo::automod::join_record(&state.pool, chat_id, MEMBER_ID)
        .await
        .unwrap();
    let new: Message = serde_json::from_value(json!({
        "message_id": 86,
        "date": 1_700_000_000,
        "chat": chat_json(chat_id),
        "from": user_json(MEMBER_ID, "Member"),
        "text": "https://example.com",
        "entities": [{"type": "url", "offset": 0, "length": 19}]
    }))
    .unwrap();
    cmd_protect::on_text(bot, new, state.clone()).await.unwrap();
    assert_eq!(calls_named(&calls, "deletemessage").len(), 1);
}

#[tokio::test]
async fn run_button_executes_runnable_commands() {
    let chat_id = BASE_CHAT_ID - 50;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let q: CallbackQuery = serde_json::from_value(json!({
        "id": "cb-run-1",
        "from": user_json(ADMIN_ID, "Admin"),
        "chat_instance": "ci",
        "message": message_json(chat_id, 900, "card"),
        "data": "run:notes"
    }))
    .unwrap();
    ferris_bot::cmd_core::on_run_callback(bot.clone(), q, state.clone())
        .await
        .unwrap();
    assert!(
        !calls_named(&calls, "sendmessage").is_empty(),
        "run:notes must actually answer"
    );

    let q: CallbackQuery = serde_json::from_value(json!({
        "id": "cb-run-2",
        "from": user_json(ADMIN_ID, "Admin"),
        "chat_instance": "ci",
        "message": message_json(chat_id, 901, "card"),
        "data": "run:ban"
    }))
    .unwrap();
    ferris_bot::cmd_core::on_run_callback(bot, q, state.clone())
        .await
        .unwrap();
    let answers = calls_named(&calls, "answercallbackquery");
    assert!(
        answers.iter().any(|a| a
            .get("text")
            .and_then(|t| t.as_str())
            .is_some_and(|t| t.contains("needs arguments"))),
        "{answers:?}"
    );
}

#[tokio::test]
async fn setflood_media_sets_the_separate_limit() {
    let chat_id = BASE_CHAT_ID - 51;
    let Some((bot, state, _calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let update: Message =
        serde_json::from_value(admin_message_json(chat_id, 90, "/setflood media 5")).unwrap();
    cmd_protect::setflood(bot, update, state.clone(), me)
        .await
        .unwrap();
    let cfg = repo::antiflood::get(&state.pool, chat_id)
        .await
        .unwrap()
        .expect("antiflood row");
    assert_eq!(cfg.media_limit, Some(5));
}

#[tokio::test]
async fn disable_rejects_unknown_commands() {
    let chat_id = BASE_CHAT_ID - 52;
    let Some((bot, state, calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let me: teloxide::types::Me = serde_json::from_value(me_json()).unwrap();
    let update: Message =
        serde_json::from_value(admin_message_json(chat_id, 91, "/disable nonsense")).unwrap();
    ferris_bot::cmd_misc::disable(bot, update, state.clone(), me)
        .await
        .unwrap();
    assert!(
        !repo::disable::is_disabled(&state.pool, chat_id, "nonsense")
            .await
            .unwrap()
    );
    let texts: Vec<String> = calls_named(&calls, "sendmessage")
        .iter()
        .filter_map(|m| m.get("text").and_then(|t| t.as_str()).map(str::to_string))
        .collect();
    assert!(
        texts.iter().any(|t| t.contains("Unknown command")),
        "{texts:?}"
    );
}

#[tokio::test]
async fn joins_log_category_is_toggleable() {
    let chat_id = BASE_CHAT_ID - 53;
    let Some((_bot, state, _calls)) = setup(chat_id).await else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    repo::logchannels::set(&state.pool, chat_id, chat_id - 1)
        .await
        .unwrap();
    let before = repo::ferris_extra2::log_category_on(&state.pool, chat_id, "joins")
        .await
        .unwrap();
    let after = repo::ferris_extra2::log_category_toggle(&state.pool, chat_id, "joins")
        .await
        .unwrap();
    assert_eq!(after, Some(!before));
}
