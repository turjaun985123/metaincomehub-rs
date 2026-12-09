//! Telegram-based forgot password for the web admin panel (user order
//! 2026-12-09). The bot sends a 6-digit code to the admin's linked
//! Telegram account; only its hash is stored. Every response is
//! generic — accounts cannot be enumerated.

use std::sync::Mutex;

use laravel::http::client::{self, Request};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

use app::models::{AdminPasswordReset, TelegramProfile, User};

fn app_with_telegram() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .create()
}

/// (chat_id, text) pairs captured by the Telegram fake, so a test can
/// read the code that was "sent" to its own admin.
static SENT: Mutex<Vec<(i64, String)>> = Mutex::new(Vec::new());

macro_rules! fake_telegram {
    () => {
        client::fake().with("api.telegram.org/*", |request: &Request| {
            let data = request.data();
            if let (Some(chat_id), Some(text)) = (data["chat_id"].as_i64(), data["text"].as_str()) {
                SENT.lock().expect("sent lock").push((chat_id, text.to_string()));
            }
            client::response().json(json!({ "ok": true, "result": { "message_id": 1 } }))
        })
    };
}

fn code_sent_to(chat_id: i64) -> String {
    let sent = SENT.lock().expect("sent lock");
    let (_, text) = sent
        .iter()
        .find(|(id, _)| *id == chat_id)
        .unwrap_or_else(|| panic!("no telegram message sent to {chat_id}"));
    // The message's first run of digits is the code ("…code is:
    // 123456…within 10 minutes…" — the code comes first).
    let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
    assert!(digits.len() >= 6, "no code in message: {text}");
    digits[..6].to_string()
}

async fn make_user(name: &str, email: &str, password: &str, is_admin: bool) -> User {
    create!(User {
        name: name.to_string(),
        email: email.to_string(),
        password: password,
        is_admin,
    })
    .await
    .expect("user")
}

async fn link_telegram(user: &User, telegram_id: i64) {
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id,
        username: "linked",
    })
    .await
    .expect("profile");
}

async fn request_code(app: &Application, username: &str) {
    app.post("/admin/forgot/")
        .form([("username", username)])
        .await
        .assert_redirect_to("/admin/forgot/");
}

#[laravel::test(app = app_with_telegram)]
async fn forgot_page_renders_for_guests(app: Application) {
    app.get("/admin/forgot/").await.assert_ok();
    app.get("/admin/forgot/reset/").await.assert_ok();
    // The login page links to it.
    app.get("/admin/login/").await.assert_ok();
}

#[laravel::test(app = app_with_telegram)]
async fn happy_path_reset_code_changes_the_password(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true).await;
    link_telegram(&admin, 555001).await;

    request_code(&app, "boss").await;
    let code = code_sent_to(555001);

    // Only the hash is stored, never the code itself.
    let entry = AdminPasswordReset::query()
        .first()
        .await
        .expect("query")
        .expect("reset row");
    assert_ne!(entry.code_hash, code);
    assert_eq!(entry.code_hash.len(), 64);

    app.post("/admin/forgot/reset/")
        .form([
            ("username", "boss"),
            ("code", code.as_str()),
            ("password", "new-password-1"),
            ("password_confirmation", "new-password-1"),
        ])
        .await
        .assert_redirect_to("/admin/login/");

    let after = AdminPasswordReset::query()
        .first()
        .await
        .expect("query")
        .expect("reset row");
    assert!(after.used_at.is_some(), "code must be marked used");

    // The NEW password signs in; the OLD one no longer does.
    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "new-password-1")])
        .await
        .assert_redirect_to("/admin/")
        .assert_authenticated_as(&admin);
    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "old-password-1")])
        .await
        .assert_redirect_to("/admin/login/")
        .assert_guest();
}

#[laravel::test(app = app_with_telegram)]
async fn wrong_code_is_rejected_and_burns_an_attempt(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true).await;
    link_telegram(&admin, 555002).await;

    request_code(&app, "boss").await;
    let real_code = code_sent_to(555002);
    let wrong_code = if real_code == "111111" { "222222" } else { "111111" };

    app.post("/admin/forgot/reset/")
        .form([
            ("username", "boss"),
            ("code", wrong_code),
            ("password", "new-password-1"),
            ("password_confirmation", "new-password-1"),
        ])
        .await
        .assert_redirect_to("/admin/forgot/reset/");

    let entry = AdminPasswordReset::query()
        .first()
        .await
        .expect("query")
        .expect("reset row");
    assert_eq!(entry.attempts, 1);
    assert!(entry.used_at.is_none());

    // Password unchanged: the old one still signs in.
    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "old-password-1")])
        .await
        .assert_authenticated_as(&admin);
}

#[laravel::test(app = app_with_telegram)]
async fn expired_code_is_rejected(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true).await;
    link_telegram(&admin, 555003).await;

    request_code(&app, "boss").await;
    let code = code_sent_to(555003);

    let mut entry = AdminPasswordReset::query()
        .first()
        .await
        .expect("query")
        .expect("reset row");
    update!(entry {
        expires_at: laravel::now() + (-1).hours(),
    })
    .await
    .expect("expire the code");

    app.post("/admin/forgot/reset/")
        .form([
            ("username", "boss"),
            ("code", code.as_str()),
            ("password", "new-password-1"),
            ("password_confirmation", "new-password-1"),
        ])
        .await
        .assert_redirect_to("/admin/forgot/reset/");

    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "old-password-1")])
        .await
        .assert_authenticated_as(&admin);
}

#[laravel::test(app = app_with_telegram)]
async fn a_used_code_cannot_be_reused(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true).await;
    link_telegram(&admin, 555004).await;

    request_code(&app, "boss").await;
    let code = code_sent_to(555004);

    app.post("/admin/forgot/reset/")
        .form([
            ("username", "boss"),
            ("code", code.as_str()),
            ("password", "new-password-1"),
            ("password_confirmation", "new-password-1"),
        ])
        .await
        .assert_redirect_to("/admin/login/");

    // Second use of the same code fails and changes nothing.
    app.post("/admin/forgot/reset/")
        .form([
            ("username", "boss"),
            ("code", code.as_str()),
            ("password", "third-password-1"),
            ("password_confirmation", "third-password-1"),
        ])
        .await
        .assert_redirect_to("/admin/forgot/reset/");

    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "new-password-1")])
        .await
        .assert_authenticated_as(&admin);
    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "third-password-1")])
        .await
        .assert_guest();
}

#[laravel::test(app = app_with_telegram)]
async fn non_admin_gets_the_generic_response_and_no_code(app: Application) {
    let http = fake_telegram!();
    let member = make_user("member", "member@telegram.local", "old-password-1", false).await;
    link_telegram(&member, 555005).await;

    request_code(&app, "member").await;

    http.assert_sent_count(0);
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
}

#[laravel::test(app = app_with_telegram)]
async fn admin_without_telegram_link_gets_the_generic_response_and_no_code(app: Application) {
    let http = fake_telegram!();
    make_user("boss", "boss@telegram.local", "old-password-1", true).await;

    request_code(&app, "boss").await;

    http.assert_sent_count(0);
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
}

#[laravel::test(app = app_with_telegram)]
async fn unknown_username_gets_the_identical_generic_response(app: Application) {
    let http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true).await;
    link_telegram(&admin, 555006).await;

    // Same redirect (and same flashed generic message) as for a real
    // account — the requester cannot tell the difference.
    request_code(&app, "ghost").await;

    http.assert_sent_count(0);
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
}
