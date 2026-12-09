//! Forgotten password for the web admin panel — the user's own
//! design (2026-12-09). No link from the login page: the recovery
//! page lives at the unlinked /admin/forgottenpassword URL, and the
//! bot sends the one-time code to the recovery Telegram ID the admin
//! saved ahead of time on their account (Security page).
//! The page identifies the account by that Telegram ID ONLY (user
//! ruling 2026-12-09: usernames / user IDs must not trigger a code —
//! otherwise anyone could spray meaningless requests). Only the
//! code's hash is stored; every response is generic.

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

/// The flow state lives in the session, and the test client does not
/// carry cookies between requests on its own — each step threads
/// the previous response's cookies forward with `with_cookies_from`.
async fn request_code(app: &Application, telegram_id: &str) -> laravel::testing::TestResponse {
    let response = app
        .post("/admin/forgottenpassword")
        .form([("telegram_id", telegram_id)])
        .await;
    response.assert_redirect_to("/admin/forgottenpassword");
    response
}

/// Page 1, step 2: confirm the code. A correct code redirects to
/// the password page; anything else returns to page 1.
async fn confirm_code(
    app: &Application,
    from: &laravel::testing::TestResponse,
    code: &str,
) -> laravel::testing::TestResponse {
    app.post("/admin/forgottenpassword/confirm/")
        .with_cookies_from(from)
        .form([("code", code)])
        .await
}

/// Page 2: set the new password (the code is burned only here).
async fn set_password(
    app: &Application,
    from: &laravel::testing::TestResponse,
    password: &str,
) -> laravel::testing::TestResponse {
    app.post("/admin/forgottenpassword/password/")
        .with_cookies_from(from)
        .form([("password", password), ("password_confirmation", password)])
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
async fn happy_path_walks_both_pages(app: Application) {
    let _http = fake_telegram!();
    // No TelegramProfile at all — the saved recovery ID is the target.
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555001)).await;

    // Step 1: request by Telegram ID — the code goes to the saved ID.
    let step1 = request_code(&app, "555001").await;
    let code = code_sent_to(555001);

    // Only the hash is stored, never the code itself.
    let entry = AdminPasswordReset::query()
        .first()
        .await
        .expect("query")
        .expect("reset row");
    assert_ne!(entry.code_hash, code);
    assert_eq!(entry.code_hash.len(), 64);

    // A wrong code burns an attempt and stays on page 1.
    let wrong_code = if code == "111111" { "222222" } else { "111111" };
    confirm_code(&app, &step1, wrong_code)
        .await
        .assert_redirect_to("/admin/forgottenpassword");
    let entry = AdminPasswordReset::query()
        .first()
        .await
        .expect("query")
        .expect("reset row");
    assert_eq!(entry.attempts, 1);
    assert!(entry.used_at.is_none(), "confirming must not burn the code");

    // The right code confirms → password page.
    let confirmed = confirm_code(&app, &step1, &code).await;
    confirmed.assert_redirect_to("/admin/forgottenpassword/password/");
    app.get("/admin/forgottenpassword/password/")
        .with_cookies_from(&confirmed)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/ForgottenPasswordPassword");

    // Page 2 sets the password — and only now is the code burned.
    set_password(&app, &confirmed, "new-password-1")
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
async fn password_page_requires_a_confirmed_code(app: Application) {
    let _http = fake_telegram!();
    make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555030)).await;

    // Fresh session: no pending request at all → back to page 1.
    app.get("/admin/forgottenpassword/password/")
        .await
        .assert_redirect_to("/admin/forgottenpassword");

    // A requested (but unconfirmed) code is not enough either.
    let step1 = request_code(&app, "555030").await;
    app.get("/admin/forgottenpassword/password/")
        .with_cookies_from(&step1)
        .await
        .assert_redirect_to("/admin/forgottenpassword");

    // Nor can the password be set without the confirmed state.
    set_password(&app, &step1, "new-password-1")
        .await
        .assert_redirect_to("/admin/forgottenpassword");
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

    request_code(&app, "555010").await;
    // The code went to the SAVED recovery ID, not the profile's chat.
    let _ = code_sent_to(555010);
    let sent = SENT.lock().expect("sent lock");
    assert!(
        sent.iter().all(|(id, _)| *id != 999999),
        "profile chat must not receive the code"
    );
}

#[laravel::test(app = app_with_telegram)]
async fn username_and_user_id_no_longer_trigger_a_code(app: Application) {
    // User ruling 2026-12-09: ONLY the saved Telegram ID works on
    // the recovery page — a username or the database user ID must
    // silently produce nothing (no code, no send), so nobody can
    // spray meaningless requests with guessable identifiers.
    let http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555011)).await;

    request_code(&app, "boss").await;
    request_code(&app, &admin.id.to_string()).await;

    http.assert_sent_count(0);
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
}

#[laravel::test(app = app_with_telegram)]
async fn wrong_code_is_rejected_and_burns_an_attempt(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555002)).await;

    let step1 = request_code(&app, "555002").await;
    let real_code = code_sent_to(555002);
    let wrong_code = if real_code == "111111" { "222222" } else { "111111" };

    confirm_code(&app, &step1, wrong_code)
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

    let step1 = request_code(&app, "555003").await;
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

    // The expired code is rejected at the CONFIRM step already.
    confirm_code(&app, &step1, &code)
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

    let step1 = request_code(&app, "555004").await;
    let code = code_sent_to(555004);

    let confirmed = confirm_code(&app, &step1, &code).await;
    confirmed.assert_redirect_to("/admin/forgottenpassword/password/");
    let done = set_password(&app, &confirmed, "new-password-1").await;
    done.assert_redirect_to("/admin/login/");

    // Second use of the same code fails and changes nothing: the
    // flow state was cleared on success, and the code itself is used.
    confirm_code(&app, &done, &code)
        .await
        .assert_redirect_to("/admin/forgottenpassword");
    set_password(&app, &done, "third-password-1")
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
async fn code_expiring_before_the_password_submit_fails(app: Application) {
    // The 10-minute expiry applies at the final step too: confirm in
    // time, let the code lapse, and the password submit fails
    // generic and sends the flow back to page 1.
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555031)).await;

    let step1 = request_code(&app, "555031").await;
    let code = code_sent_to(555031);
    let confirmed = confirm_code(&app, &step1, &code).await;
    confirmed.assert_redirect_to("/admin/forgottenpassword/password/");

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

    set_password(&app, &confirmed, "new-password-1")
        .await
        .assert_redirect_to("/admin/forgottenpassword");

    // Password unchanged: the old one still signs in.
    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "old-password-1")])
        .await
        .assert_authenticated_as(&admin);
}

#[laravel::test(app = app_with_telegram)]
async fn non_admin_with_a_saved_id_gets_the_generic_response_and_no_code(app: Application) {
    let http = fake_telegram!();
    make_user("member", "member@telegram.local", "old-password-1", false, Some(555005)).await;

    // Even the non-admin's own saved Telegram ID triggers nothing.
    request_code(&app, "555005").await;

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

    // The linked profile's Telegram ID is not a recovery ID: asking
    // with it matches no account's saved recovery ID.
    request_code(&app, "555006").await;

    http.assert_sent_count(0);
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
}

#[laravel::test(app = app_with_telegram)]
async fn unknown_telegram_id_gets_the_identical_generic_response(app: Application) {
    let http = fake_telegram!();
    make_user("boss", "boss@telegram.local", "old-password-1", true, Some(555007)).await;

    // Same redirect (and same flashed generic message) as for a real
    // account — the requester cannot tell the difference.
    request_code(&app, "999999").await;

    http.assert_sent_count(0);
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
}

#[laravel::test(app = app_with_telegram)]
async fn recovery_id_is_saved_from_the_security_page(app: Application) {
    let _http = fake_telegram!();
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true, None).await;

    // The Security page carries the saved value as a prop…
    app.get("/admin/security/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Security")
        .equals("recovery_telegram_id", "");

    // …and the Dashboard no longer does (the card moved out).
    app.get("/admin/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Dashboard")
        .missing("recovery_telegram_id");

    // Non-admins cannot open the Security page.
    let member = make_user("looker", "looker@telegram.local", "old-password-1", false, None).await;
    app.get("/admin/security/").acting_as(&member).await.assert_forbidden();

    app.post("/admin/security/recovery-telegram/")
        .acting_as(&admin)
        .form([("telegram_id", "555020")])
        .await
        .assert_redirect_to("/admin/security/");

    let after = User::find(admin.id).await.expect("query").expect("user");
    assert_eq!(after.recovery_telegram_id, Some(555020));

    // …and the saved ID is immediately usable for recovery.
    request_code(&app, "555020").await;
    let _ = code_sent_to(555020);

    // A non-numeric value is rejected and changes nothing.
    app.post("/admin/security/recovery-telegram/")
        .acting_as(&admin)
        .form([("telegram_id", "not-a-number")])
        .await
        .assert_redirect_to("/admin/security/");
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

#[laravel::test(app = app_with_telegram)]
async fn undelivered_code_burns_no_cooldown_and_leaves_no_row(app: Application) {
    // B-M3: Telegram rejects the send (bot blocked / not a member) —
    // the reset row must be removed, so neither the 1-minute cooldown
    // nor the hourly cap counts the phantom send, and an immediate
    // retry is attempted again.
    let http = client::fake().with(
        "api.telegram.org/*",
        client::response().status(403).json(json!({
            "ok": false, "error_code": 403,
            "description": "Forbidden: bot was blocked by the user",
        })),
    );
    make_user("boss", "boss-fail@telegram.local", "old-password-1", true, Some(555090)).await;

    request_code(&app, "555090").await;
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
    http.assert_sent_count(1);

    // Immediate retry: not swallowed by a cooldown — a second send is
    // attempted, and still no row remains.
    request_code(&app, "555090").await;
    assert_eq!(AdminPasswordReset::query().count().await.expect("count"), 0);
    http.assert_sent_count(2);
}
