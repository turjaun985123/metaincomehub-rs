//! Gate/access matrix tests (PARITY.md "Gate & access rules"): the
//! Telegram gate, the ban gate, and the admin panel's independence from
//! both — audited against the original `metaincomehub/middleware.py`
//! and the source views' `@login_required` map.

use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

use app::models::{TelegramProfile, User};

async fn make_user(email: &str, is_admin: bool) -> User {
    create!(User {
        name: "Person",
        email: email.to_string(),
        password: "secret",
        is_admin,
    })
    .await
    .expect("user")
}

async fn make_profile(user: &User, telegram_id: i64, is_banned: bool) -> TelegramProfile {
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id,
        username: format!("user{telegram_id}"),
        is_banned,
    })
    .await
    .expect("profile")
}

#[laravel::test]
async fn guests_are_redirected_from_public_pages_to_require_telegram(app: Application) {
    // Source: every public view is @login_required with
    // LOGIN_URL = '/require-telegram/'.
    for path in [
        "/",
        "/coins/",
        "/instagram-work/",
        "/all-links/",
        "/payments/settings/",
        "/api/auth/profile/",
        "/api/auth/history/",
    ] {
        app.get(path).await.assert_redirect_to("/require-telegram");
    }
}

#[laravel::test]
async fn valid_telegram_session_opens_public_pages(app: Application) {
    let (user, _profile) = {
        let user = make_user("gate-ok@telegram.local", false).await;
        let profile = make_profile(&user, 424242, false).await;
        (user, profile)
    };

    app.get("/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok();

    app.get("/coins/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok();
}

#[laravel::test]
async fn stale_telegram_cookie_redirects_to_require_telegram(app: Application) {
    let user = make_user("gate-stale@telegram.local", false).await;
    make_profile(&user, 434343, false).await;

    // Session token exists (user signed in via Telegram) but the WebView
    // cookie is gone — the source middleware blocks exactly this case.
    app.get("/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .await
        .assert_redirect_to("/require-telegram/");

    app.get("/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "some-other-token")
        .await
        .assert_redirect_to("/require-telegram/");
}

#[laravel::test]
async fn banned_telegram_user_is_redirected_to_banned_page(app: Application) {
    let user = make_user("gate-banned@telegram.local", false).await;
    make_profile(&user, 444444, true).await;

    app.get("/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_redirect_to("/banned/");
}

#[laravel::test]
async fn expired_suspension_auto_clears(app: Application) {
    let user = make_user("gate-expired@telegram.local", false).await;
    let profile = create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 454545,
        username: "user454545",
        is_banned: true,
        banned_until: Some(laravel::now() - 1.hours()),
    })
    .await
    .expect("profile");

    app.get("/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok();

    let after = TelegramProfile::find(profile.id)
        .await
        .expect("query")
        .expect("profile");
    assert!(!after.is_banned);
    assert!(after.banned_until.is_none());
}

#[laravel::test]
async fn banned_profile_does_not_block_the_admin_panel(app: Application) {
    // One user, both hats: a banned Telegram profile AND an admin
    // account. The ban gate must not touch the admin session (source:
    // /admin/ is in both middlewares' skip lists; Django admin sat
    // entirely outside the Telegram gate).
    let admin = create!(User {
        name: "boss",
        email: "boss-banned@telegram.local",
        password: "correct-horse",
        is_admin: true,
    })
    .await
    .expect("admin");
    make_profile(&admin, 464646, true).await;

    let login = app
        .post("/admin/login/")
        .form([("username", "boss"), ("password", "correct-horse")])
        .await;
    login.assert_redirect_to("/admin/").assert_authenticated_as(&admin);

    app.get("/admin/").with_cookies_from(&login).await.assert_ok();
}

#[laravel::test]
async fn profile_less_admin_session_is_gated_on_public_pages_but_not_the_panel(app: Application) {
    // User rule 2026-12-09 ("without telegram every page will show
    // required telegram"): the web admin login creates a session whose
    // account has NO Telegram profile. On public pages that counts as
    // "no Telegram" — the full site must NOT open — while /admin/ keeps
    // working on the admin session alone.
    let admin = create!(User {
        name: "boss2",
        email: "boss2@telegram.local",
        password: "correct-horse",
        is_admin: true,
    })
    .await
    .expect("admin");

    let login = app
        .post("/admin/login/")
        .form([("username", "boss2"), ("password", "correct-horse")])
        .await;
    login.assert_redirect_to("/admin/").assert_authenticated_as(&admin);

    app.get("/")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/require-telegram/");
    app.get("/coins/")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/require-telegram/");
    app.get("/admin/").with_cookies_from(&login).await.assert_ok();
}

#[laravel::test]
async fn storage_paths_skip_the_telegram_gate(app: Application) {
    // Source: /media/ is in both middlewares' skip lists; uploaded files
    // live under /storage/ in the RS port. Even with a stale WebView
    // cookie, a media path must not be gate-redirected (404 = the file
    // simply does not exist).
    let user = make_user("gate-media@telegram.local", false).await;
    make_profile(&user, 474747, false).await;

    app.get("/storage/coins/no-such-file.jpg")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .await
        .assert_not_found();
}
