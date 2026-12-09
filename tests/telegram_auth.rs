use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_redirected_from_home_to_require_telegram(app: Application) {
    // The framework's auth redirect normalizes the login page URL to
    // /require-telegram (the source's LOGIN_URL is /require-telegram/;
    // both spellings serve the page — see the next test).
    app.get("/").await.assert_redirect_to("/require-telegram");
}

#[laravel::test]
async fn require_telegram_page_renders_without_trailing_slash(app: Application) {
    app.get("/require-telegram").await.assert_ok();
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

// ── Audit fix wave 1 (S-F6): tg-login `next` open redirect ───────────

fn app_with_bot_token() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456789:fake-token-for-unit-tests-only")
        .create()
}

/// Sign init_data exactly like Telegram does (same construction as
/// the `verify_init_data` unit tests in services/telegram.rs).
fn signed_init_data(auth_date: i64) -> String {
    use hmac::{Hmac, Mac};
    type HmacSha256 = Hmac<sha2::Sha256>;
    let user = r#"{"id":279058397,"first_name":"Vladislav","last_name":"Kibenko","username":"vdkfrost","language_code":"ru","is_premium":true}"#;
    let pairs = [
        ("auth_date", auth_date.to_string()),
        ("query_id", "AAHdF6IQAAAAAN0XohDhrOrc".to_string()),
        ("user", user.to_string()),
    ];
    let mut sorted = pairs.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    let check = sorted
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut secret = HmacSha256::new_from_slice(b"WebAppData").unwrap();
    secret.update(b"123456789:fake-token-for-unit-tests-only");
    let key = secret.finalize().into_bytes();
    let mut mac = HmacSha256::new_from_slice(&key).unwrap();
    mac.update(check.as_bytes());
    let hash = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let encoded_user = user.replace('%', "%25").replace('&', "%26").replace('=', "%3D");
    format!("query_id=AAHdF6IQAAAAAN0XohDhrOrc&user={encoded_user}&auth_date={auth_date}&hash={hash}")
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[laravel::test(app = app_with_bot_token)]
async fn tg_login_external_next_falls_back_to_root(app: Application) {
    let data = signed_init_data(now_unix());
    app.post("/api/auth/tg-login/")
        .form([("init_data", data.as_str()), ("next", "https://evil.example/phish")])
        .await
        .assert_redirect_to("/");

    // Protocol-relative URLs are external too.
    let data = signed_init_data(now_unix());
    app.post("/api/auth/tg-login/")
        .form([("init_data", data.as_str()), ("next", "//evil.example/phish")])
        .await
        .assert_redirect_to("/");
}

#[laravel::test(app = app_with_bot_token)]
async fn tg_login_local_next_is_honoured(app: Application) {
    let data = signed_init_data(now_unix());
    app.post("/api/auth/tg-login/")
        .form([("init_data", data.as_str()), ("next", "/coins/")])
        .await
        .assert_redirect_to("/coins/");
}
