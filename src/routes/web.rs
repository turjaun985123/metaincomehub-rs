use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    admin, admin_auth, admin_configs, admin_events, admin_instagram, admin_users, coins, home, instagram, links,
    payments,
    telegram_auth,
};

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

    route.get("/instagram-work/", instagram::index);
    route.get("/instagram-work/submit/{id}/used-methods/", instagram::used_methods);
    route.get("/instagram-work/submit/{id}/", instagram::submit_form);
    route.post("/instagram-work/submit/{id}/", instagram::submit_store);

    route.get("/payments/settings/", payments::settings);
    route.get("/payments/api/methods/", payments::api_list);
    route.post("/payments/api/methods/save/", payments::api_save);
    route.post("/payments/api/methods/{id}/delete/", payments::api_delete);
    route.get("/payments/api/methods/list-grouped/", payments::api_list_grouped);
    route.post("/payments/api/methods/batch-save/", payments::api_batch_save);
    route.post("/payments/api/methods/batch-delete/", payments::api_batch_delete);
    route.get("/payments/api/used-methods/", payments::api_used_methods);

    // Coin photos live on Telegram (file_id); the proxy streams the
    // bytes without exposing the bot token. `/media/` is in both gate
    // skip lists, like the source's media handling.
    route.get("/media/coins/{id}", coins::coin_photo_proxy);
    route.get("/media/broadcasts/{id}", coins::broadcast_photo_proxy);

    route.get("/all-links/", links::index);
    route.get("/all-links/work-methods/", links::work_methods);
    route.get("/all-links/work-methods/{id}/thumbnail/", links::thumbnail_proxy);
    route.get("/all-links/apks/", links::apks);
    route.get("/all-links/channels/", links::channels);
    route.get("/all-links/about-us/", links::about_us);

    // Web admin login (source: Django admin username/password login).
    // `/admin/` paths sit in both gate skip lists, so these stay reachable
    // without a session; the POST is throttled against brute force.
    route.get("/admin/login/", admin_auth::login_page);
    route
        .post("/admin/login/", admin_auth::login)
        .middleware(Throttle::per_minute(10).bucket("admin-login"));
    route.post("/admin/logout/", admin_auth::logout);
    // Telegram-based forgotten password (the user's own design,
    // 2026-12-09): NO link from the login page — the recovery page
    // lives at this unlinked URL, which admins save ahead of time
    // together with the recovery Telegram ID stored on their account
    // (Security page). The code is sent by the bot to that
    // saved ID. Both POSTs are throttled like the login POST.
    route.get("/admin/forgottenpassword/", admin_auth::forgotten_page);
    route
        .post("/admin/forgottenpassword/", admin_auth::forgotten_request)
        .middleware(Throttle::per_minute(10).bucket("admin-forgotten"));
    route
        .post("/admin/forgottenpassword/confirm/", admin_auth::forgotten_confirm)
        .middleware(Throttle::per_minute(10).bucket("admin-forgotten-confirm"));
    route.get(
        "/admin/forgottenpassword/password/",
        admin_auth::forgotten_password_page,
    );
    route
        .post("/admin/forgottenpassword/password/", admin_auth::forgotten_password_set)
        .middleware(Throttle::per_minute(10).bucket("admin-forgotten-password"));
    route.get("/admin/security/", admin_auth::security_page);
    route.post("/admin/security/recovery-telegram/", admin_auth::save_recovery_telegram);
    // Change password (Security page): throttled like the login POST —
    // it verifies the current password, so it is a guessing surface
    // for anyone holding a live admin session.
    route
        .post("/admin/security/change-password/", admin_auth::change_password)
        .middleware(Throttle::per_minute(10).bucket("admin-change-password"));

    // Custom admin panel (is_admin-gated inside the handlers). The
    // router is trailing-slash-insensitive, so the dashboard route
    // below also serves `/admin`; guests for both spellings are sent
    // to the panel login by the `admin_gate` middleware.
    // Admin realtime stream (SSE): new-order signal + broadcast
    // progress for the panel shell. Same admin gate as every panel
    // page; the handler re-checks is_admin.
    route.get("/admin/events/", admin_events::events);
    route.get("/admin/coins/", admin::coins_index);
    route.post("/admin/coins/{id}/image/", admin::coin_image_store);
    route.post("/admin/coins/{id}/image/remove/", admin::coin_image_remove);
    route.get("/admin/coins/{id}/json/", admin::coin_json);
    route.get("/admin/broadcast/", admin::broadcast_index);
    route.post("/admin/broadcast/", admin::broadcast_store);
    // Literal-ish order: {id} routes after the index/store pair.
    route.get("/admin/", admin::dashboard);
    route.get("/admin/orders/", admin::orders_index);
    route.get("/admin/orders/{order_id}/", admin::order_show);
    route.post("/admin/orders/bulk/", admin::orders_bulk);
    route.post("/admin/coins/order/{order_id}/quick-action/", admin::order_quick_action);
    route.get("/admin/coins/new/", admin::coin_create_form);
    route.post("/admin/coins/new/", admin::coin_store);
    route.get("/admin/coins/{id}/edit/", admin::coin_edit_form);
    route.post("/admin/coins/{id}/edit/", admin::coin_update);
    route.post("/admin/coins/{id}/delete/", admin::coin_delete);
    route.post(
        "/admin/coins/{id}/toggle-sender-token/",
        admin::coin_toggle_sender_token,
    );
    route.post("/admin/coins/{id}/toggle-hidden/", admin::coin_toggle_hidden);
    route.post("/admin/coins/reorder/", admin::coin_reorder);
    route.post("/admin/coins/delete-orders/", admin::coins_delete_orders);
    route.get("/admin/sessions/", admin_instagram::sessions_index);
    route.post("/admin/sessions/{id}/toggle/", admin_instagram::session_toggle);
    route.get("/admin/sessions/new/", admin_instagram::session_create_form);
    route.post("/admin/sessions/new/", admin_instagram::session_store);
    route.get("/admin/sessions/{id}/edit/", admin_instagram::session_edit_form);
    route.post("/admin/sessions/{id}/edit/", admin_instagram::session_update);
    route.post("/admin/sessions/{id}/delete/", admin_instagram::session_delete);
    route.get("/admin/sessions/{id}/download/", admin_instagram::download_page);
    route.get("/admin/sessions/{id}/report/", admin_instagram::report_page);
    route.post("/admin/sessions/{id}/report/", admin_instagram::report_process);
    route.get("/admin/submissions/", admin_instagram::submissions_index);
    route.post(
        "/admin/submissions/delete-except-last/",
        admin_instagram::submissions_delete_except_last,
    );
    route.get("/admin/users/", admin_users::users_index);
    route.post("/admin/users/action/", admin_users::profiles_action);
    route.get("/admin/configs/", admin_configs::configs_index);
    route.get("/admin/configs/bot/", admin_configs::configs_bot);
    route.get("/admin/configs/gate/", admin_configs::configs_gate);
    route.get("/admin/configs/about/", admin_configs::configs_about);
    route.get("/admin/configs/links/", admin_configs::configs_links);
    route.get("/admin/configs/methods/", admin_configs::configs_methods);
    route.get("/admin/configs/payments/", admin_configs::configs_payments);
    route.get("/admin/configs/reports/", admin_configs::configs_reports);
    route.post("/admin/configs/start-message/", admin_configs::start_message_save);
    route.post("/admin/configs/required/", admin_configs::required_config_save);
    route.post("/admin/configs/about/", admin_configs::about_config_save);
    route.post("/admin/configs/home-buttons/", admin_configs::home_button_store);
    route.post(
        "/admin/configs/home-buttons/{id}/delete/",
        admin_configs::home_button_delete,
    );
    route.post("/admin/configs/global-methods/", admin_configs::global_method_store);
    route.post(
        "/admin/configs/global-methods/{id}/delete/",
        admin_configs::global_method_delete,
    );
    route.post("/admin/configs/apks/", admin_configs::apk_store);
    route.post("/admin/configs/apks/{id}/delete/", admin_configs::apk_delete);
    route.post("/admin/configs/work-methods/", admin_configs::work_method_store);
    route.post(
        "/admin/configs/work-methods/{id}/delete/",
        admin_configs::work_method_delete,
    );
    route.post("/admin/configs/channels/", admin_configs::channel_store);
    route.post("/admin/configs/channels/{id}/delete/", admin_configs::channel_delete);
    route.post("/admin/configs/socials/", admin_configs::social_store);
    route.post("/admin/configs/socials/{id}/delete/", admin_configs::social_delete);
    route.post("/admin/configs/reports/", admin_configs::report_store);
    route.post("/admin/configs/reports/{id}/delete/", admin_configs::report_delete);
    route.get("/admin/broadcast/{id}/", admin::broadcast_show);
    route.post("/admin/broadcast/{id}/send/", admin::broadcast_send);

    // laravel-rust 0.3.0: fallbacks only run for GET/HEAD, so the old
    // PreventRequestForgery exemption workaround is gone (upgrade guide).
    route.fallback(async || laravel::abort(404));
}
