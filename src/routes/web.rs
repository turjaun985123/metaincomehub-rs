use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{admin, coins, home, instagram, links, payments, telegram_auth};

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

    route.get("/all-links/", links::index);
    route.get("/all-links/work-methods/", links::work_methods);
    route.get("/all-links/work-methods/{id}/thumbnail/", links::thumbnail_proxy);
    route.get("/all-links/apks/", links::apks);
    route.get("/all-links/channels/", links::channels);
    route.get("/all-links/about-us/", links::about_us);

    // Custom admin panel (is_admin-gated inside the handlers)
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
    route.post("/admin/coins/delete-orders/", admin::coins_delete_orders);
    route.get("/admin/broadcast/{id}/", admin::broadcast_show);
    route.post("/admin/broadcast/{id}/send/", admin::broadcast_send);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
