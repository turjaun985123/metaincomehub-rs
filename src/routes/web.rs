use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{coins, home, telegram_auth};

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

    // coins (source: `coins/` include)
    route.get("/coins/", coins::index);
    route.get("/coins/api/calculate/", coins::calculate);
    route.get("/coins/search/", coins::search);
    route
        .post("/coins/telegram/webhook/", coins::webhook)
        .without_middleware::<PreventRequestForgery>();
    route.get("/coins/{id}/", coins::detail);
    route.get("/coins/{id}/order/", coins::order_form);
    route.post("/coins/{id}/order/submit/", coins::submit_order);
    route.get("/coins/order/{order_id}/success/", coins::success);
    route.get("/coins/order/{order_id}/screenshot/", coins::screenshot_proxy);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
