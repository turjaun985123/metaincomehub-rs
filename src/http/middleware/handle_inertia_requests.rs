use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{User, cached_social_links, profile_for_user};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        // Shared props mirror the original Django context processors:
        // `telegram_user_context` (the signed-in Telegram profile used by
        // the base template's nav/avatar) and `social_links_context`
        // (footer + all-links page). Guests get `null` / an empty list.
        //
        // Deep-analysis F2: the admin shell renders neither prop (it
        // uses only `admin_user`), so /admin/* skips both lookups
        // entirely; on public pages the profile is the request-memoized
        // `profile_for_user` (shared with the gates — one query total)
        // and social links come from the site cache.
        let user: Option<User> = request.user().await?;
        let path = request.path();
        let in_admin = path == "/admin" || path.starts_with("/admin/");

        let telegram_user = match &user {
            Some(user) if !in_admin => {
                let profile = profile_for_user(user.id as i64).await?;
                profile.map(|profile| {
                    json!({
                        "first_name": profile.first_name,
                        "last_name": profile.last_name,
                        "username": profile.username,
                        "telegram_id": profile.telegram_id,
                    })
                })
            }
            _ => None,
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
        let social_links = if in_admin {
            Vec::new()
        } else {
            cached_social_links().await?
        };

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
