//! Forgotten password for the web admin panel — the user's own
//! design (2026-12-09). No link from the login page: the recovery
//! page lives at the unlinked /admin/forgottenpassword URL, and the
//! bot sends the one-time code to the recovery Telegram ID the admin
//! saved ahead of time on their account (Dashboard Security card).
//! Only the code's hash is stored; every response is generic.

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
/// read the code that was "sent" to its own chat.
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

async fn make_user(name: &str, email: &str, password: &str, is_admin: bool, recovery: Option<i64>) -> User {
    create!(User {
        name: name.to_string(),
        email: email.to_string(),
        password: password,
        is_admin,
        recovery_telegram_id: recovery,
    })
    .await
    .expect("user")
}

async fn request_code(app: &Application, username: &str) {
    app.post("/admin/forgottenpassword")
        .form([("username", username)])
        .await
        .assert_redirect_to("/admin/forgottenpassword");
}

async fn submit_reset(app: &Application, username: &str, code: &str, password: &str) -> laravel::testing::TestResponse {
    app.post("/admin/forgottenpassword/reset/")
        .form([
            ("username", username),
            ("code", code),
            ("password", password),
            ("password_confirmation", password),
        ])
        .await
}

#[laravel::test(app = app_with_telegram)]
async fn forgotten_page_renders_for_guests_and_old_path_is_gone(app: Application) {
    // Both spellings work — a locked-out admin may type either.
    app.get("/admin/forgottenpassword").await.assert_ok();
    app.get("/admin/forgottenpassword/").await.assert_ok();

    // The superseded /admin/forgot/ design no longer exists.
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, None).await;
    app.get("/admin/forgot/").acting_as(&admin).await.assert_not_found();
}

#[laravel::test(app = app_with_telegram)]
async fn happy_path_code_goes_to_the_saved_recovery_id(app: Application) {
    let _http = fake_telegram!();
    // No TelegramProfile at all — the saved recovery ID is the target.
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555001)).await;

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

    submit_reset(&app, "boss", &code, "new-password-1")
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
async fn saved_recovery_id_wins_over_the_linked_profile(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555010)).await;
    create!(TelegramProfile {
        user_id: admin.id as i64,
        telegram_id: 999999,
        username: "linked",
    })
    .await
    .expect("profile");

    request_code(&app, "boss").await;
    // The code went to the SAVED recovery ID, not the profile's chat.
    let _ = code_sent_to(555010);
    let sent = SENT.lock().expect("sent lock");
    assert!(
        sent.iter().all(|(id, _)| *id != 999999),
        "profile chat must not receive the code"
    );
}

#[laravel::test(app = app_with_telegram)]
async fn account_can_be_matched_by_user_id(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555011)).await;

    request_code(&app, &admin.id.to_string()).await;
    let _ = code_sent_to(555011);
}

#[laravel::test(app = app_with_telegram)]
async fn wrong_code_is_rejected_and_burns_an_attempt(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555002)).await;

    request_code(&app, "boss").await;
    let real_code = code_sent_to(555002);
    let wrong_code = if real_code == "111111" { "222222" } else { "111111" };

    submit_reset(&app, "boss", wrong_code, "new-password-1")
        .await
        .assert_redirect_to("/admin/forgottenpassword");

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
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555003)).await;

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

    submit_reset(&app, "boss", &code, "new-password-1")
        .await
        .assert_redirect_to("/admin/forgottenpassword");

    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "old-password-1")])
        .await
        .assert_authenticated_as(&admin);
}

#[laravel::test(app = app_with_telegram)]
async fn a_used_code_cannot_be_reused(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555004)).await;

    request_code(&app, "boss").await;
    let code = code_sent_to(555004);

    submit_reset(&app, "boss", &code, "new-password-1")
        .await
        .assert_redirect_to("/admin/login/");

    // Second use of the same code fails and changes nothing.
    submit_reset(&app, "boss", &code, "third-password-1")
        .await
        .assert_redirect_to("/admin/forgottenpassword");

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
async fn non_admin_with_a_saved_id_gets_the_generic_response_and_no_code(app: Application) {
    let http = fake_telegram!();
    make_user("member", "member@telegram.local", "old-password-1", false, Some(555005)).await;

    request_code(&app, "member").await;

    http.assert_sent_count(0);
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
}

#[laravel::test(app = app_with_telegram)]
async fn admin_without_a_saved_id_gets_the_generic_response_and_no_code(app: Application) {
    let http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, None).await;
    // Even a linked Telegram profile does not substitute for the
    // saved recovery ID (the user's design).
    create!(TelegramProfile {
        user_id: admin.id as i64,
        telegram_id: 555006,
        username: "linked",
    })
    .await
    .expect("profile");

    request_code(&app, "boss").await;

    http.assert_sent_count(0);
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
}

#[laravel::test(app = app_with_telegram)]
async fn unknown_username_gets_the_identical_generic_response(app: Application) {
    let http = fake_telegram!();
    make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555007)).await;

    // Same redirect (and same flashed generic message) as for a real
    // account — the requester cannot tell the difference.
    request_code(&app, "ghost").await;

    http.assert_sent_count(0);
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
}

#[laravel::test(app = app_with_telegram)]
async fn recovery_id_is_saved_from_the_dashboard_security_card(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, None).await;

    // The dashboard carries the saved value as a prop.
    app.get("/admin/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Dashboard")
        .equals("recovery_telegram_id", "");

    app.post("/admin/security/recovery-telegram/")
        .acting_as(&admin)
        .form([("telegram_id", "555020")])
        .await
        .assert_redirect_to("/admin/");

    let after = User::find(admin.id).await.expect("query").expect("user");
    assert_eq!(after.recovery_telegram_id, Some(555020));

    // …and the saved ID is immediately usable for recovery.
    request_code(&app, "boss").await;
    let _ = code_sent_to(555020);

    // A non-numeric value is rejected and changes nothing.
    app.post("/admin/security/recovery-telegram/")
        .acting_as(&admin)
        .form([("telegram_id", "not-a-number")])
        .await
        .assert_redirect_to("/admin/");
    let after = User::find(admin.id).await.expect("query").expect("user");
    assert_eq!(after.recovery_telegram_id, Some(555020));

    // Non-admins cannot use the endpoint at all.
    let member = make_user("member", "member@telegram.local", "old-password-1", false, None).await;
    app.post("/admin/security/recovery-telegram/")
        .acting_as(&member)
        .form([("telegram_id", "555021")])
        .await
        .assert_forbidden();
}
