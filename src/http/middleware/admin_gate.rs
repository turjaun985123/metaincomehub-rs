//! Admin-panel guest gate.
//!
//! The framework allows ONE marked login page per app, and
//! `home::require_telegram` holds that mark (the source's `LOGIN_URL`)
//! — so the `Authenticated` extractor would send admin-panel guests to
//! the Telegram gate, which is wrong for the panel: its own login lives
//! at `/admin/login/` (the source's Django admin login). This middleware
//! runs ahead of the handlers for `/admin` + `/admin/*` and sends
//! guests to the panel login instead, remembering the intended admin
//! URL in the session so `admin_auth::login` can land them there after
//! signing in. Authenticated users pass straight through: admins reach
//! the handlers, and non-admins get the handlers' own 403
//! (`require_admin`) — never the Telegram gate. Public paths are not
//! touched, so public guest behaviour (→ `/require-telegram/`) is
//! unchanged.

use laravel::auth::Auth;
use laravel::http::{Method, Next, Request, Response, middleware};

use crate::models::User;

/// Session key holding the admin URL a guest originally asked for.
pub const ADMIN_INTENDED: &str = "admin_intended";

/// The panel's own auth endpoints must stay reachable for guests.
/// The forgotten-password paths are exempt in both spellings: the
/// router is trailing-slash-insensitive, this comparison is not, and
/// a locked-out admin may well type the link without the slash.
const EXEMPT: [&str; 10] = [
    "/admin/login/",
    "/admin/logout/",
    "/admin/forgottenpassword",
    "/admin/forgottenpassword/",
    "/admin/forgottenpassword/confirm",
    "/admin/forgottenpassword/confirm/",
    "/admin/forgottenpassword/password",
    "/admin/forgottenpassword/password/",
    "/admin/forgottenpassword/reset",
    "/admin/forgottenpassword/reset/",
];

#[middleware]
pub async fn admin_panel_gate(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let path = request.path().to_string();
    let in_admin = path == "/admin" || path.starts_with("/admin/");
    if !in_admin || EXEMPT.contains(&path.as_str()) {
        return Ok(next.run(request).await);
    }

    if auth.user().await?.is_some() {
        return Ok(next.run(request).await);
    }

    // Only GETs are remembered: a bounced POST loses its body anyway,
    // and the follow-up visit after login is always a GET.
    if request.method() == Method::GET
        && let Ok(session) = request.session()
    {
        session.put(ADMIN_INTENDED, path);
    }

    Ok(Response::new("")
        .with_status(302)
        .with_header("location", "/admin/login/"))
}
