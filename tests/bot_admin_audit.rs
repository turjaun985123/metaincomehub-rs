//! Audit fix wave 1 (S-F2/B-H6): bot `/admin` login throttling and
//! private-chat-only handling. Attempts are throttled per Telegram
//! ID in-process, so each test uses its own Telegram ID.

use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{BotAdminSession, User};

async fn make_admin() -> User {
    create!(User {
        name: "Person",
        email: "botboss@telegram.local",
        password: "password-password",
        is_admin: true,
    })
    .await
    .expect("admin")
}

/// Real Telegram update_ids are unique per update (the webhook now
/// dedupes on them, audit B-M13), so fixtures must not reuse one.
fn next_update_id() -> i64 {
    use std::sync::atomic::{AtomicI64, Ordering};
    static NEXT: AtomicI64 = AtomicI64::new(1_000_000);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn webhook_message(telegram_id: i64, chat_id: i64, chat_type: &str, text: &str) -> String {
    json!({
        "update_id": next_update_id(),
        "message": {
            "message_id": 10,
            "from": { "id": telegram_id, "first_name": "Boss" },
            "chat": { "id": chat_id, "type": chat_type },
            "text": text,
        },
    })
    .to_string()
}

async fn post_admin(app: &Application, telegram_id: i64, chat_id: i64, chat_type: &str, text: &str) {
    app.post("/coins/telegram/webhook/")
        .body(webhook_message(telegram_id, chat_id, chat_type, text))
        .header("content-type", "application/json")
        .await
        .assert_ok();
}

async fn session_count() -> u64 {
    BotAdminSession::query().count().await.expect("count")
}

#[laravel::test]
async fn sixth_bad_attempt_locks_out_even_the_correct_password(app: Application) {
    let _http = client::fake();
    make_admin().await;
    let id = 880001;

    // Five failed attempts inside the window…
    for _ in 0..5 {
        post_admin(&app, id, id, "private", "/admin botboss@telegram.local wrong-pass").await;
    }
    assert_eq!(session_count().await, 0);

    // …and the sixth attempt is refused WITHOUT a credential check:
    // even the correct password opens no session during lockout.
    post_admin(
        &app,
        id,
        id,
        "private",
        "/admin botboss@telegram.local password-password",
    )
    .await;
    assert_eq!(session_count().await, 0);
}

#[laravel::test]
async fn login_below_the_limit_still_works(app: Application) {
    let _http = client::fake();
    make_admin().await;
    let id = 880003;

    for _ in 0..4 {
        post_admin(&app, id, id, "private", "/admin botboss@telegram.local wrong-pass").await;
    }
    assert_eq!(session_count().await, 0);

    post_admin(
        &app,
        id,
        id,
        "private",
        "/admin botboss@telegram.local password-password",
    )
    .await;
    assert_eq!(session_count().await, 1);
}

#[laravel::test]
async fn admin_command_is_ignored_outside_private_chats(app: Application) {
    let _http = client::fake();
    make_admin().await;
    let id = 880004;

    // Correct credentials in a group chat: no session, no login.
    post_admin(
        &app,
        id,
        -100555,
        "group",
        "/admin botboss@telegram.local password-password",
    )
    .await;
    assert_eq!(session_count().await, 0);

    // Same in a channel.
    post_admin(
        &app,
        id,
        -100777,
        "channel",
        "/admin botboss@telegram.local password-password",
    )
    .await;
    assert_eq!(session_count().await, 0);

    // The same credentials in a private chat work.
    post_admin(
        &app,
        id,
        id,
        "private",
        "/admin botboss@telegram.local password-password",
    )
    .await;
    assert_eq!(session_count().await, 1);
}
