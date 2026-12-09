//! Web admin login (source parity: Django admin's username/password login
//! at `/admin/`). The RS port originally had no web login at all — the
//! only sign-in was Telegram WebApp initData — so the custom admin panel
//! could never be reached from a plain browser. These handlers accept the
//! SAME credentials as the bot `/admin` login (`bot_admin.rs`): a `User`
//! matched by email or name, `is_admin` required, framework hash check.

use laravel::auth::Auth;
use laravel::http::Response;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::middleware::ADMIN_INTENDED;
use crate::models::User;

/// `/admin` without the trailing slash canonicalizes to the dashboard
/// URL. Guests never get here — the `admin_gate` middleware has already
/// sent them to the login page.
pub async fn admin_root() -> laravel::Result<Response> {
    Ok(Redirect::to("/admin/").into_response())
}

#[laravel::input]
pub struct AdminLoginInput {
    pub username: Option<String>,
    pub password: Option<String>,
}

/// Login form. Deliberately NOT `#[laravel::auth::page(login)]`:
/// `home::require_telegram` holds that mark (the source's `LOGIN_URL`),
/// so guests hitting protected pages keep landing on the Telegram gate;
/// this page is reached by its direct URL instead.
pub async fn login_page() -> laravel::Result<Page> {
    Ok(inertia::render("Admin/Login", props! {}))
}

fn invalid_login() -> laravel::Result<Response> {
    inertia::flash("error", "Invalid username or password.")?;
    Ok(Redirect::to("/admin/login/").into_response())
}

/// Authenticate an admin by username (email or name) + password — the
/// exact lookup the bot `/admin` command performs — then establish the
/// framework web session (same `auth.login` the tg-login flow uses).
/// On success the admin lands on the panel URL they originally asked
/// for (stored by the `admin_gate` middleware), or the dashboard.
pub async fn login(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Response> {
    let input: AdminLoginInput = request.parse().unwrap_or(AdminLoginInput {
        username: None,
        password: None,
    });
    let (Some(username), Some(password)) = (input.username, input.password) else {
        return invalid_login();
    };
    let username = username.trim().to_string();
    if username.is_empty() || password.is_empty() {
        return invalid_login();
    }

    let user = User::query()
        .filter(User::email.eq(username.clone()))
        .first()
        .await?
        .or(User::query().filter(User::name.eq(username)).first().await?);

    let authenticated = match &user {
        Some(user) if user.is_admin => laravel::hash::check(&password, &user.password).await,
        _ => false,
    };

    let Some(user) = user.filter(|_| authenticated) else {
        return invalid_login();
    };

    auth.login(&user).await?;

    // Honour the URL the guest originally asked for, as long as it is
    // a panel URL (never the login/logout endpoints themselves).
    let target = session
        .pull::<String>(ADMIN_INTENDED)
        .filter(|url| {
            url == "/admin"
                || (url.starts_with("/admin/") && url != "/admin/login/" && url != "/admin/logout/")
        })
        .map(|url| if url == "/admin" { "/admin/".to_string() } else { url })
        .unwrap_or_else(|| "/admin/".to_string());
    Ok(Redirect::to(target).into_response())
}

/// End the web session and return to the login page.
pub async fn logout(auth: Auth<User>) -> laravel::Result<Response> {
    auth.logout().await?;
    Ok(Redirect::to("/admin/login/").into_response())
}
