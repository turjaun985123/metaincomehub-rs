//! Telegram WebApp framing (user report 2026-12-09: the Mini App works
//! in mobile Telegram but does not open properly in Telegram
//! Web/Desktop). Telegram Web embeds the app in a cross-origin iframe,
//! and the framework's default `X-Frame-Options: SAMEORIGIN` makes
//! desktop browsers refuse to render it; mobile WebViews tolerate the
//! flow, which is why only desktop broke.
//!
//! This middleware runs OUTSIDE `SecurityHeaders` in the web group
//! (see `src/app.rs`): for every non-admin response it removes
//! `X-Frame-Options` and sets an explicit `frame-ancestors` CSP that
//! allows framing only by Telegram and the site itself. `/admin/*`
//! keeps the default SAMEORIGIN protection untouched.

use laravel::http::{HeaderValue, Next, Request, Response, middleware};

#[middleware]
pub async fn telegram_framing(request: Request, next: Next) -> laravel::Result<Response> {
    let path = request.path().to_string();
    let mut response = next.run(request).await;
    if !path.starts_with("/admin/") {
        let headers = response.headers_mut();
        headers.remove("x-frame-options");
        headers.insert(
            "content-security-policy",
            HeaderValue::from_static("frame-ancestors https://web.telegram.org https://*.telegram.org 'self'"),
        );
    }
    Ok(response)
}
