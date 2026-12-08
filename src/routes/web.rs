use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{home, telegram_auth};

pub fn routes(route: &mut Router) {
    route.get("/", home::index);
    route.get("/require-telegram/", home::require_telegram);
    route.get("/banned/", home::banned);

    // telegram_auth (source: `api/auth/` include, session-based, CSRF-exempt login)
    route
        .post("/api/auth/tg-login/", telegram_auth::tg_login)
        .without_middleware::<PreventRequestForgery>();
    route.get("/api/auth/profile/", telegram_auth::profile);
    route.get("/api/auth/history/", telegram_auth::history);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
