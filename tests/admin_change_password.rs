//! Change password on the Security page (user report 2026-12-10:
//! the custom panel had no way to change the admin password — the
//! source's Django admin did). The current password is verified
//! first; the new-password rules are the forgotten-password flow's
//! (at least 8 characters, confirmation must match). A successful
//! change keeps this session signed in, signs out other devices
//! (framework password fingerprint), and drops bot admin sessions
//! plus outstanding reset codes, exactly as a completed reset does.

use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

use app::models::{AdminPasswordReset, BotAdminSession, User};

async fn make_user(name: &str, email: &str, password: &str, is_admin: bool) -> User {
    create!(User {
        name: name.to_string(),
        email: email.to_string(),
        password: laravel::hash::make(password).await.expect("hash"),
        is_admin,
    })
    .await
    .expect("user")
}

async fn stored_password_works(user_id: u64, password: &str) -> bool {
    let user = User::find(user_id).await.expect("query").expect("user");
    laravel::hash::check(password, &user.password).await
}

#[laravel::test]
async fn admin_changes_password_and_stays_signed_in(app: Application) {
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true).await;

    // A live bot admin session and an outstanding reset code exist —
    // both must die with the password change.
    create!(BotAdminSession {
        telegram_id: 555030,
        user_id: admin.id as i64,
        expires_at: laravel::now() + 12.hours(),
    })
    .await
    .expect("bot session");
    create!(AdminPasswordReset {
        user_id: admin.id as i64,
        code_hash: "outstanding".to_string(),
        expires_at: laravel::now() + 10.minutes(),
    })
    .await
    .expect("reset row");

    // Sign in for real, so the session fingerprint is in play.
    let login = app
        .post("/admin/login/")
        .form([("username", "boss"), ("password", "old-password-1")])
        .await;
    login.assert_redirect_to("/admin/");

    let changed = app
        .post("/admin/security/change-password/")
        .with_cookies_from(&login)
        .form([
            ("current_password", "old-password-1"),
            ("password", "new-password-2"),
            ("password_confirmation", "new-password-2"),
        ])
        .await;
    changed.assert_redirect_to("/admin/security/");

    // This session survives the change…
    app.get("/admin/security/")
        .with_cookies_from(&changed)
        .await
        .assert_ok();

    // …the new password signs in, the old one no longer does…
    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "new-password-2")])
        .await
        .assert_redirect_to("/admin/");
    app.post("/admin/login/")
        .form([("username", "boss"), ("password", "old-password-1")])
        .await
        .assert_redirect_to("/admin/login/");

    // …and the bot session + outstanding reset code are gone.
    assert_eq!(
        BotAdminSession::query()
            .filter(BotAdminSession::user_id.eq(admin.id as i64))
            .count()
            .await
            .expect("count"),
        0
    );
    assert_eq!(
        AdminPasswordReset::query()
            .filter(AdminPasswordReset::user_id.eq(admin.id as i64))
            .count()
            .await
            .expect("count"),
        0
    );
}

#[laravel::test]
async fn wrong_current_password_changes_nothing(app: Application) {
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true).await;

    app.post("/admin/security/change-password/")
        .acting_as(&admin)
        .form([
            ("current_password", "not-the-password"),
            ("password", "new-password-2"),
            ("password_confirmation", "new-password-2"),
        ])
        .await
        .assert_redirect_to("/admin/security/");

    assert!(stored_password_works(admin.id, "old-password-1").await);
    assert!(!stored_password_works(admin.id, "new-password-2").await);
}

#[laravel::test]
async fn mismatched_confirmation_is_rejected(app: Application) {
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true).await;

    app.post("/admin/security/change-password/")
        .acting_as(&admin)
        .form([
            ("current_password", "old-password-1"),
            ("password", "new-password-2"),
            ("password_confirmation", "new-password-3"),
        ])
        .await
        .assert_redirect_to("/admin/security/");

    assert!(stored_password_works(admin.id, "old-password-1").await);
    assert!(!stored_password_works(admin.id, "new-password-2").await);
}

#[laravel::test]
async fn too_short_new_password_is_rejected_like_the_reset_flow(app: Application) {
    let admin = make_user("boss", "boss@telegram.local", "old-password-1", true).await;

    // 7 characters — one under the reset flow's minimum of 8.
    app.post("/admin/security/change-password/")
        .acting_as(&admin)
        .form([
            ("current_password", "old-password-1"),
            ("password", "short-7"),
            ("password_confirmation", "short-7"),
        ])
        .await
        .assert_redirect_to("/admin/security/");

    assert!(stored_password_works(admin.id, "old-password-1").await);
    assert!(!stored_password_works(admin.id, "short-7").await);
}

#[laravel::test]
async fn non_admin_and_guest_cannot_change_passwords(app: Application) {
    let member = make_user("member", "member@telegram.local", "old-password-1", false).await;

    app.post("/admin/security/change-password/")
        .acting_as(&member)
        .form([
            ("current_password", "old-password-1"),
            ("password", "new-password-2"),
            ("password_confirmation", "new-password-2"),
        ])
        .await
        .assert_forbidden();
    assert!(stored_password_works(member.id, "old-password-1").await);

    // Guests are sent to the panel login by the admin gate.
    app.post("/admin/security/change-password/")
        .form([
            ("current_password", "old-password-1"),
            ("password", "new-password-2"),
            ("password_confirmation", "new-password-2"),
        ])
        .await
        .assert_redirect_to("/admin/login/");
}
