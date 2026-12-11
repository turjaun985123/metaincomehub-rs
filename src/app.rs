use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::http::layer;
use laravel::http::middleware::SecurityHeaders;
use laravel::{Application, inertia, model};
use tower_http::compression::CompressionLayer;

use crate::http::middleware::{
    HandleInertiaRequests, admin_panel_gate, ban_check, extra_security_headers, telegram_check, telegram_framing,
};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            // tg_web_check must stay JS-readable: the Telegram WebView script
            // refreshes it every 30s (source TelegramCheckMiddleware design).
            middleware.replace(EncryptCookies::except(["tg_web_check"]));
            // SecurityHeaders moves from the global stack into the web/api
            // groups (the framework docs' own pattern) so the Telegram
            // WebApp framing middleware can sit OUTSIDE it in the web
            // group: SecurityHeaders' `or_insert` would otherwise restore
            // the X-Frame-Options that telegram_framing removes for
            // Telegram-frameable public pages. /admin/* keeps SAMEORIGIN.
            middleware.remove::<SecurityHeaders>();
            // gzip for Inertia JSON + Vite bundles (deep-analysis F6;
            // framework docs' Tower-layer pattern). The default
            // predicate never compresses text/event-stream, so the
            // admin SSE stream stays unbuffered, nor images.
            middleware.append(layer(CompressionLayer::new()));
            middleware.web(|web| {
                web.prepend(SecurityHeaders);
                web.prepend(telegram_framing);
                web.prepend(extra_security_headers);
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(telegram_check)
                    .append(ban_check)
                    .append(admin_panel_gate);
            });
            middleware.api(|api| {
                api.prepend(SecurityHeaders);
                api.prepend(extra_security_headers);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
