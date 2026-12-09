use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::User;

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

#[laravel::test]
async fn admin_login_page_renders_for_guests(app: Application) {
    app.get("/admin/login/").await.assert_ok();
}

#[laravel::test]
async fn guests_are_sent_to_the_panel_login_from_admin_paths(app: Application) {
    // The framework's one marked login page is /require-telegram/ (the
    // public site's gate) — admin guests must land on the PANEL login
    // instead, from the bare /admin, the dashboard, and deep pages.
    for path in [
        "/admin",
        "/admin/",
        "/admin/orders/",
        "/admin/coins/",
        "/admin/users/",
        "/admin/broadcast/",
        "/admin/configs/",
    ] {
        app.get(path).await.assert_redirect_to("/admin/login/");
    }
}

#[laravel::test]
async fn admin_without_trailing_slash_resolves_to_the_dashboard(app: Application) {
    // The router is trailing-slash-insensitive: /admin IS the
    // dashboard route, no redirect needed.
    let admin = make_user("boss", "boss@telegram.local", "correct-horse", true).await;

    app.get("/admin").acting_as(&admin).await.assert_ok();
    app.get("/admin/").acting_as(&admin).await.assert_ok();
}

#[laravel::test]
async fn login_after_a_deep_link_lands_back_on_the_requested_page(app: Application) {
    make_user("boss", "boss@telegram.local", "correct-horse", true).await;

    // Guest asks for a deep admin page and is bounced to the login…
    let bounced = app.get("/admin/orders/").await;
    bounced.assert_redirect_to("/admin/login/");

    // …signs in on that same session, and lands where they were headed.
    let login = app
        .post("/admin/login/")
        .with_cookies_from(&bounced)
        .form([("username", "boss"), ("password", "correct-horse")])
        .await;
    login.assert_redirect_to("/admin/orders/");

    app.get("/admin/orders/").with_cookies_from(&login).await.assert_ok();
}

#[laravel::test]
async fn non_admin_session_gets_the_panel_denial_not_the_telegram_gate(app: Application) {
    let member = make_user("member", "member@telegram.local", "correct-horse", false).await;

    app.get("/admin/").acting_as(&member).await.assert_forbidden();
    app.get("/admin").acting_as(&member).await.assert_forbidden();
}

#[laravel::test]
async fn admin_login_rejects_wrong_password(app: Application) {
    make_user("boss", "boss@telegram.local", "correct-horse", true).await;

    let response = app
        .post("/admin/login/")
        .form([("username", "boss"), ("password", "wrong")])
        .await;
    response.assert_redirect_to("/admin/login/").assert_guest();

    // Still gated afterwards — to the panel's own login, not the
    // Telegram gate.
    app.get("/admin/")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/admin/login/");
}

#[laravel::test]
async fn admin_login_rejects_unknown_user(app: Application) {
    make_user("boss", "boss@telegram.local", "correct-horse", true).await;

    app.post("/admin/login/")
        .form([("username", "nobody"), ("password", "correct-horse")])
        .await
        .assert_redirect_to("/admin/login/")
        .assert_guest();
}

#[laravel::test]
async fn admin_login_rejects_non_admin_with_correct_password(app: Application) {
    make_user("member", "member@telegram.local", "correct-horse", false).await;

    app.post("/admin/login/")
        .form([("username", "member"), ("password", "correct-horse")])
        .await
        .assert_redirect_to("/admin/login/")
        .assert_guest();
}

#[laravel::test]
async fn admin_login_by_name_succeeds_and_opens_the_panel(app: Application) {
    let admin = make_user("boss", "boss@telegram.local", "correct-horse", true).await;

    let response = app
        .post("/admin/login/")
        .form([("username", "boss"), ("password", "correct-horse")])
        .await;
    response.assert_redirect_to("/admin/").assert_authenticated_as(&admin);

    app.get("/admin/").with_cookies_from(&response).await.assert_ok();
}

#[laravel::test]
async fn admin_login_by_email_succeeds(app: Application) {
    let admin = make_user("boss", "boss@telegram.local", "correct-horse", true).await;

    app.post("/admin/login/")
        .form([("username", "boss@telegram.local"), ("password", "correct-horse")])
        .await
        .assert_redirect_to("/admin/")
        .assert_authenticated_as(&admin);
}

#[laravel::test]
async fn admin_logout_returns_to_gated_state(app: Application) {
    let admin = make_user("boss", "boss@telegram.local", "correct-horse", true).await;

    let login = app
        .post("/admin/login/")
        .form([("username", "boss"), ("password", "correct-horse")])
        .await;
    login.assert_authenticated_as(&admin);

    let logout = app.post("/admin/logout/").with_cookies_from(&login).await;
    logout.assert_redirect_to("/admin/login/").assert_guest();

    app.get("/admin/")
        .with_cookies_from(&logout)
        .await
        .assert_redirect_to("/admin/login/");
}
