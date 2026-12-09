use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{SocialLink, TelegramProfile, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        // Shared props mirror the original Django context processors:
        // `telegram_user_context` (the signed-in Telegram profile used by
        // the base template's nav/avatar) and `social_links_context`
        // (footer + all-links page). Guests get `null` / an empty list.
        let user: Option<User> = request.user().await?;
        let telegram_user = match &user {
            Some(user) => {
                let profile = TelegramProfile::query()
                    .filter(TelegramProfile::user_id.eq(user.id as i64))
                    .first()
                    .await?;
                profile.map(|profile| {
                    json!({
                        "first_name": profile.first_name,
                        "last_name": profile.last_name,
                        "username": profile.username,
                        "telegram_id": profile.telegram_id,
                    })
                })
            }
            None => None,
        };
        // The admin app shell shows the signed-in admin's identity in its
        // app-bar; non-admin users and guests get `null`.
        let admin_user = match &user {
            Some(user) if user.is_admin => Some(json!({
                "name": user.name,
                "email": user.email,
            })),
            _ => None,
        };
        let socials = SocialLink::query()
            .filter(SocialLink::is_active.eq(true))
            .order_by(SocialLink::order.asc())
            .get()
            .await?;
        let social_links: Vec<_> = socials
            .iter()
            .map(|link| {
                json!({
                    "platform": link.platform,
                    "url": link.url,
                    "icon_class": link.icon_class,
                })
            })
            .collect();

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            telegram_user,
            admin_user,
            social_links,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
