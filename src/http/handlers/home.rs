use laravel::auth::{Auth, Authenticated};
use laravel::inertia::{self, Page, props};

use crate::models::{User, cached_bot_link, cached_home_buttons, profile_for_user};

/// Source `home`: login-required, active HomeButtons ordered by `order`.
/// Guests are redirected by the framework to the login page, which is
/// `require_telegram` below (source `LOGIN_URL = '/require-telegram/'`).
/// Buttons come from the site cache (forgotten on Configs edits).
pub async fn index(_user: Authenticated<User>) -> laravel::Result<Page> {
    let buttons = cached_home_buttons().await?;

    Ok(inertia::render("Home", props! { buttons }))
}

#[laravel::auth::page(login)]
pub async fn require_telegram() -> laravel::Result<Page> {
    let bot_link = cached_bot_link().await?;

    Ok(inertia::render("RequireTelegram", props! { bot_link }))
}

/// Source `banned`: shows the profile (ban reason / suspension) when known.
pub async fn banned(auth: Auth<User>) -> laravel::Result<Page> {
    let profile = match auth.user().await? {
        Some(user) => profile_for_user(user.id as i64).await?,
        None => None,
    };

    Ok(inertia::render("Banned", props! { profile }))
}
