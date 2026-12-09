//! `TelegramCheckMiddleware` + `BanCheckMiddleware` from
//! `metaincomehub/middleware.py` (source behaviour, framework idioms).

use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::model::update;

use crate::models::{TelegramProfile, User};

const TELEGRAM_CHECK_SKIP: [&str; 7] = [
    "/api/auth/tg-login/",
    "/require-telegram/",
    "/admin/",
    "/static/",
    "/media/",
    // RS equivalent of the source's `/media/` skip: uploaded files are
    // served from the public disk under `/storage/` (e.g. coin photos).
    "/storage/",
    "/build/",
];

const BAN_CHECK_SKIP: [&str; 8] = [
    "/api/auth/tg-login/",
    "/require-telegram/",
    "/banned/",
    "/admin/",
    "/static/",
    "/media/",
    "/storage/",
    "/build/",
];

fn redirect_to(path: &str) -> Response {
    Response::new("").with_status(302).with_header("location", path)
}

/// The panel is exempt from both gates (skip lists below), but the
/// prefix entries only cover `/admin/…` — the router also serves the
/// dashboard at the bare `/admin` spelling, which must skip too.
fn in_admin(path: &str) -> bool {
    path == "/admin" || path.starts_with("/admin/")
}

async fn profile_for(auth: &Auth<User>) -> laravel::Result<Option<TelegramProfile>> {
    let Some(user) = auth.user().await? else {
        return Ok(None);
    };
    TelegramProfile::query()
        .filter(TelegramProfile::user_id.eq(user.id as i64))
        .first()
        .await
}

/// Blocks authenticated Telegram users whose `tg_web_check` cookie does not
/// match the session token — the cookie can only be kept alive by JavaScript
/// running inside the Telegram WebView (source docstring, middleware.py).
///
/// User rule (2026-12-09): without Telegram, EVERY public page shows
/// Telegram Required. In the source every account was created by a
/// Telegram login, so a session always had a profile; the user-ordered
/// web admin login created profile-less sessions, which must therefore
/// count as "no Telegram" here. Guests still pass through — the
/// handlers' own auth sends them to /require-telegram/ as before.
#[middleware]
pub async fn telegram_check(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let path = request.path().to_string();
    if in_admin(&path) || TELEGRAM_CHECK_SKIP.iter().any(|p| path.starts_with(p)) {
        return Ok(next.run(request).await);
    }

    let Some(user) = auth.user().await? else {
        return Ok(next.run(request).await);
    };
    let profile = TelegramProfile::query()
        .filter(TelegramProfile::user_id.eq(user.id as i64))
        .first()
        .await?;
    if profile.is_none() {
        tracing::warn!(
            path,
            user_id = user.id,
            "TelegramCheck blocked profile-less session (no Telegram linked)"
        );
        return Ok(redirect_to("/require-telegram/"));
    }

    let (session_token, cookie_token) = {
        let session = request.session()?;
        (session.get::<String>("tg_web_token"), request.cookie("tg_web_check"))
    };

    if let (Some(session_token), Some(cookie_token)) = (&session_token, &cookie_token)
        && session_token == cookie_token
    {
        return Ok(next.run(request).await);
    }

    tracing::warn!(
        path,
        has_session_token = session_token.is_some(),
        has_cookie_token = cookie_token.is_some(),
        "TelegramCheck blocked request (likely a plain browser)"
    );

    Ok(redirect_to("/require-telegram/").without_cookie("tg_web_check"))
}

/// Blocks banned Telegram users; expired suspensions auto-clear (source).
#[middleware]
pub async fn ban_check(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let path = request.path().to_string();
    if in_admin(&path) || BAN_CHECK_SKIP.iter().any(|p| path.starts_with(p)) {
        return Ok(next.run(request).await);
    }

    let Some(mut profile) = profile_for(&auth).await? else {
        return Ok(next.run(request).await);
    };

    let now: laravel::time::Timestamp = laravel::now().into();
    if profile.is_banned
        && let Some(until) = profile.banned_until
        && until <= now
    {
        update!(profile {
            is_banned: false,
            banned_until: None::<laravel::time::Timestamp>,
        })
        .await?;
        return Ok(next.run(request).await);
    }

    if profile.is_banned {
        tracing::info!(
            telegram_id = profile.telegram_id,
            reason = profile.ban_reason,
            "BanCheck blocked user"
        );
        return Ok(redirect_to("/banned/"));
    }

    Ok(next.run(request).await)
}
