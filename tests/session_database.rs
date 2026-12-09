use laravel::testing::prelude::*;

/// Boot the test application with database-backed sessions, as production
/// runs (SESSION_DRIVER=database), instead of the memory driver the rest of
/// the suite uses.
fn app_with_database_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

/// Regression test: the "postgres" connection used to be a hardcoded
/// password-less URL (`postgres://postgres@127.0.0.1/laravel`), so on any host
/// without trust auth the database session driver could not connect and every
/// session-backed route (e.g. GET /admin/) 500'd. With the connection taken
/// from DATABASE_URL, the session read/write behind this redirect succeeds.
#[laravel::test(app = app_with_database_sessions)]
async fn guest_admin_request_redirects_with_database_sessions(app: Application) {
    app.get("/admin/").await.assert_redirect();
}
