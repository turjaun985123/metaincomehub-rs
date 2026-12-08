use laravel::auth::{Auth, Authenticated};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{HomeButton, TelegramProfile, User};

/// Source `home`: login-required, active HomeButtons ordered by `order`.
/// Guests are redirected by the framework to the login page, which is
/// `require_telegram` below (source `LOGIN_URL = '/require-telegram/'`).
pub async fn index(_user: Authenticated<User>) -> laravel::Result<Page> {
    let buttons = HomeButton::query()
        .filter(HomeButton::is_active.eq(true))
        .order_by(HomeButton::order.asc())
        .get()
        .await?;

    Ok(inertia::render("Home", props! { buttons }))
}

#[laravel::auth::page(login)]
pub async fn require_telegram() -> laravel::Result<Page> {
    let bot_link = crate::models::TelegramRequiredConfig::query()
        .first()
        .await?
        .map(|c| c.bot_link)
        .unwrap_or_else(|| "https://t.me/".to_string());

    Ok(inertia::render("RequireTelegram", props! { bot_link }))
}

/// Source `banned`: shows the profile (ban reason / suspension) when known.
pub async fn banned(auth: Auth<User>) -> laravel::Result<Page> {
    let profile = match auth.user().await? {
        Some(user) => {
            TelegramProfile::query()
                .filter(TelegramProfile::user_id.eq(user.id as i64))
                .first()
                .await?
        }
        None => None,
    };

    Ok(inertia::render("Banned", props! { profile }))
}
