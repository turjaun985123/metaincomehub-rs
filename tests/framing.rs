//! Telegram WebApp framing headers (workstream H, user report
//! 2026-12-09): public pages must be frameable by Telegram Web/Desktop
//! (no `X-Frame-Options: SAMEORIGIN`, explicit frame-ancestors CSP),
//! while the admin panel keeps the default framing protection.

use laravel::testing::prelude::*;

const TELEGRAM_FRAME_ANCESTORS: &str = "frame-ancestors https://web.telegram.org https://*.telegram.org 'self'";

#[laravel::test]
async fn public_pages_allow_telegram_framing(app: Application) {
    app.get("/require-telegram/")
        .await
        .assert_ok()
        .assert_header_missing("x-frame-options")
        .assert_header("content-security-policy", TELEGRAM_FRAME_ANCESTORS);

    // The gate redirect itself is a public-surface response too.
    app.get("/")
        .await
        .assert_redirect_to("/require-telegram")
        .assert_header_missing("x-frame-options")
        .assert_header("content-security-policy", TELEGRAM_FRAME_ANCESTORS);
}

#[laravel::test]
async fn admin_pages_keep_framing_protection(app: Application) {
    app.get("/admin/login/")
        .await
        .assert_ok()
        .assert_header("x-frame-options", "SAMEORIGIN")
        .assert_header_missing("content-security-policy");
}
