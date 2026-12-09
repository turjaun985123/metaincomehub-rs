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
async fn admin_login_rejects_wrong_password(app: Application) {
    make_user("boss", "boss@telegram.local", "correct-horse", true).await;

    let response = app
        .post("/admin/login/")
        .form([("username", "boss"), ("password", "wrong")])
        .await;
    response.assert_redirect_to("/admin/login/").assert_guest();

    // Still gated afterwards.
    app.get("/admin/")
        .with_cookies_from(&response)
        .await
        .assert_redirect_to("/require-telegram");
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
        .assert_redirect_to("/require-telegram");
}
