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
    // Bare `/admin` is the dashboard too (trailing-slash-insensitive
    // router) — it keeps SAMEORIGIN like every /admin/* page.
    if path != "/admin" && !path.starts_with("/admin/") {
        let headers = response.headers_mut();
        headers.remove("x-frame-options");
        headers.insert(
            "content-security-policy",
            HeaderValue::from_static("frame-ancestors https://web.telegram.org https://*.telegram.org 'self'"),
        );
    }
    Ok(response)
}

/// Audit D-M4: the framework's `SecurityHeaders` sets only
/// X-Frame-Options + nosniff. Add Referrer-Policy everywhere and
/// HSTS whenever the app is publicly served over HTTPS: the request
/// itself is secure, or `APP_URL` is https (the tunnel deployment —
/// TLS terminates at ngrok and the framework strips
/// `x-forwarded-proto` from untrusted proxies, so the configured
/// public URL is the reliable signal; browsers ignore HSTS received
/// over plain HTTP anyway).
/// No `includeSubDomains`/preload: the public hostname is a tunnel
/// domain today, and pinning subdomains is the operator's call.
#[middleware]
pub async fn extra_security_headers(request: Request, next: Next) -> laravel::Result<Response> {
    let secure = request.is_secure() || laravel::config().app.url.starts_with("https://");
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        "referrer-policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    if secure {
        headers.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    Ok(response)
}
