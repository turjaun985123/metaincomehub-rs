use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_redirected_from_home_to_require_telegram(app: Application) {
    app.get("/").await.assert_redirect_to("/require-telegram/");
}

#[laravel::test]
async fn require_telegram_page_renders(app: Application) {
    app.get("/require-telegram/").await.assert_ok();
}

#[laravel::test]
async fn banned_page_renders(app: Application) {
    app.get("/banned/").await.assert_ok();
}

#[laravel::test]
async fn tg_login_rejects_invalid_init_data_as_json(app: Application) {
    app.post("/api/auth/tg-login/")
        .json(json!({ "init_data": "query_id=AAE&user=%7B%22id%22%3A1%7D&auth_date=1&hash=deadbeef" }))
        .await
        .assert_forbidden()
        .assert_json(json!({ "ok": false, "error": "Invalid or expired init data" }));
}

#[laravel::test]
async fn tg_login_without_init_data_redirects_form_posts(app: Application) {
    app.post("/api/auth/tg-login/")
        .form([("next", "/")])
        .await
        .assert_redirect_to("/require-telegram/");
}
