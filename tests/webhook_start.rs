//! User-ordered deviation (2026-12-09): a private-chat `/start` registers
//! the sender's TelegramProfile so bot starters join the broadcast
//! audience. The source only sent the welcome message on `/start`.

use laravel::http::client::{self, Request};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{BotStartMessage, TelegramProfile, User};
use app::services::{broadcast, telegram};

fn start_update(telegram_id: i64, username: &str, first_name: &str) -> serde_json::Value {
    json!({
        "message": {
            "text": "/start",
            "chat": { "id": telegram_id, "type": "private" },
            "from": {
                "id": telegram_id,
                "username": username,
                "first_name": first_name,
                "last_name": "Sender",
                "language_code": "en",
                "is_premium": false,
            },
        },
    })
}

async fn profile_count() -> usize {
    TelegramProfile::query().get().await.expect("profiles").len()
}

async fn audience_ids() -> Vec<i64> {
    broadcast::audience()
        .await
        .expect("audience")
        .iter()
        .map(|p| p.telegram_id)
        .collect()
}

#[laravel::test]
async fn start_registers_profile_and_linked_user(app: Application) {
    app.post("/coins/telegram/webhook/")
        .json(start_update(555001, "starter", "Start"))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));

    assert_eq!(profile_count().await, 1);
    let profile = TelegramProfile::query()
        .filter(TelegramProfile::telegram_id.eq(555001_i64))
        .first()
        .await
        .expect("query")
        .expect("profile");
    assert_eq!(profile.username, "starter");
    let user = User::find(profile.user_id as u64)
        .await
        .expect("query")
        .expect("linked user");
    assert_eq!(user.email, "tg_555001@telegram.local");
    assert_eq!(audience_ids().await, vec![555001]);
}

#[laravel::test]
async fn start_with_payload_registers(app: Application) {
    let mut update = start_update(555002, "payload", "Pay");
    update["message"]["text"] = json!("/start ref123");
    app.post("/coins/telegram/webhook/").json(update).await.assert_ok();
    assert_eq!(profile_count().await, 1);
    assert_eq!(audience_ids().await, vec![555002]);
}

#[laravel::test]
async fn second_start_updates_without_duplicating(app: Application) {
    app.post("/coins/telegram/webhook/")
        .json(start_update(555003, "old_name", "Old"))
        .await
        .assert_ok();
    app.post("/coins/telegram/webhook/")
        .json(start_update(555003, "new_name", "New"))
        .await
        .assert_ok();

    assert_eq!(profile_count().await, 1);
    assert_eq!(User::query().get().await.expect("users").len(), 1);
    let profile = TelegramProfile::query()
        .filter(TelegramProfile::telegram_id.eq(555003_i64))
        .first()
        .await
        .expect("query")
        .expect("profile");
    assert_eq!(profile.username, "new_name");
    assert_eq!(profile.first_name, "New");
}

#[laravel::test]
async fn start_keeps_banned_profile_banned_and_out_of_audience(app: Application) {
    let user = create!(User {
        name: "Banned",
        email: "tg_555004@telegram.local",
        password: "password-password",
    })
    .await
    .expect("user");
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 555004_i64,
        username: "banned",
        is_banned: true,
    })
    .await
    .expect("profile");

    app.post("/coins/telegram/webhook/")
        .json(start_update(555004, "banned", "Banned"))
        .await
        .assert_ok();

    assert_eq!(profile_count().await, 1);
    let profile = TelegramProfile::query()
        .filter(TelegramProfile::telegram_id.eq(555004_i64))
        .first()
        .await
        .expect("query")
        .expect("profile");
    assert!(profile.is_banned);
    assert!(audience_ids().await.is_empty());
}

#[laravel::test]
async fn start_clears_bot_blocked_and_restores_audience(app: Application) {
    let user = create!(User {
        name: "Blocker",
        email: "tg_555005@telegram.local",
        password: "password-password",
    })
    .await
    .expect("user");
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 555005_i64,
        username: "blocker",
        bot_blocked: true,
    })
    .await
    .expect("profile");
    assert!(audience_ids().await.is_empty());

    app.post("/coins/telegram/webhook/")
        .json(start_update(555005, "blocker", "Blocker"))
        .await
        .assert_ok();

    let profile = TelegramProfile::query()
        .filter(TelegramProfile::telegram_id.eq(555005_i64))
        .first()
        .await
        .expect("query")
        .expect("profile");
    assert!(!profile.bot_blocked);
    assert_eq!(audience_ids().await, vec![555005]);
}

#[laravel::test]
async fn non_start_text_does_not_register(app: Application) {
    let mut update = start_update(555006, "chatter", "Chat");
    update["message"]["text"] = json!("hello there");
    app.post("/coins/telegram/webhook/").json(update).await.assert_ok();
    assert_eq!(profile_count().await, 0);
}

#[laravel::test]
async fn group_start_does_not_register(app: Application) {
    let mut update = start_update(555007, "groupie", "Group");
    update["message"]["chat"] = json!({ "id": -100123, "type": "group" });
    app.post("/coins/telegram/webhook/").json(update).await.assert_ok();
    assert_eq!(profile_count().await, 0);
}

// ── Full Telegram styles in the bot start message (user order 2026-12-09:
// "Bot message-eo puro style diye dao"). The configurable message now goes
// through the same telegram_format converter as broadcasts instead of the
// source's *bold*-only `_escape_mdv2`, with the same plain-text fallback. ──

/// Request payloads captured by the start-message tests' Telegram fake.
static START_SENT: std::sync::Mutex<Vec<serde_json::Value>> = std::sync::Mutex::new(Vec::new());

async fn seed_start_message(text: &str) {
    create!(BotStartMessage {
        message_text: text.to_string(),
        button_text: "Open MetaIncomeHub".to_string(),
    })
    .await
    .expect("start message");
}

fn start_payloads(chat_id: i64) -> Vec<serde_json::Value> {
    START_SENT
        .lock()
        .expect("lock")
        .iter()
        .filter(|p| p["chat_id"] == json!(chat_id))
        .cloned()
        .collect()
}

#[laravel::test]
async fn start_message_sends_full_telegram_styles(_app: Application) {
    seed_start_message("**Welcome** _friend_ __vip__ ~~old~~ ||secret|| `code` [Join](https://t.me/example) v1.0!")
        .await;

    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        START_SENT.lock().expect("lock").push(request.data().clone());
        client::response().json(json!({ "ok": true, "result": {} }))
    });

    telegram::send_start_message("123456:fake-token", 777001)
        .await
        .expect("start send");

    let mine = start_payloads(777001);
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0]["parse_mode"], json!("MarkdownV2"));
    assert_eq!(
        mine[0]["text"],
        json!("*Welcome* _friend_ __vip__ ~old~ ||secret|| `code` [Join](https://t.me/example) v1\\.0\\!")
    );
    // The Mini App button rides along unchanged.
    assert_eq!(
        mine[0]["reply_markup"]["inline_keyboard"][0][0]["text"],
        json!("Open MetaIncomeHub")
    );
}

#[laravel::test]
async fn start_message_parse_error_falls_back_to_plain_text(_app: Application) {
    seed_start_message("**Welcome** everyone").await;

    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        let data = request.data().clone();
        START_SENT.lock().expect("lock").push(data.clone());
        if data.get("parse_mode").is_some() {
            client::response().status(400).json(json!({
                "ok": false, "error_code": 400,
                "description": "Bad Request: can't parse entities: Unsupported start tag",
            }))
        } else {
            client::response().json(json!({ "ok": true, "result": {} }))
        }
    });

    telegram::send_start_message("123456:fake-token", 777002)
        .await
        .expect("start send");

    let mine = start_payloads(777002);
    assert_eq!(mine.len(), 2, "formatted attempt + plain fallback");
    assert_eq!(mine[0]["parse_mode"], json!("MarkdownV2"));
    assert!(mine[1].get("parse_mode").is_none());
    assert_eq!(mine[1]["text"], json!("**Welcome** everyone"));
    assert_eq!(
        mine[1]["reply_markup"]["inline_keyboard"][0][0]["text"],
        json!("Open MetaIncomeHub")
    );
}

#[laravel::test]
async fn start_message_with_malformed_styles_still_delivers(_app: Application) {
    seed_start_message("**oops unclosed and 100% sure!").await;

    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        START_SENT.lock().expect("lock").push(request.data().clone());
        client::response().json(json!({ "ok": true, "result": {} }))
    });

    telegram::send_start_message("123456:fake-token", 777003)
        .await
        .expect("start send");

    // The unclosed marker degrades to escaped plain text inside the
    // MarkdownV2 payload — one send, no rejection, no fallback needed.
    let mine = start_payloads(777003);
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0]["parse_mode"], json!("MarkdownV2"));
    assert_eq!(mine[0]["text"], json!("\\*\\*oops unclosed and 100% sure\\!"));
}
