//! Custom admin — users & Telegram profiles: ban/unban and timed
//! suspensions with the source admin actions' exact field semantics
//! (`telegram_auth/admin.py`).

use laravel::auth::Authenticated;
use laravel::http::Response;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use serde_json::json;

use crate::http::handlers::admin_instagram::require_admin;
use crate::models::{Order, Submission, TelegramProfile, User};

#[derive(Serialize)]
struct ProfileAdminView {
    id: i64,
    telegram_id: i64,
    display_name: String,
    username: String,
    is_premium: bool,
    is_banned: bool,
    ban_status: String,
    ban_reason: String,
    bot_blocked: bool,
    order_count: i64,
    submission_count: i64,
    joined: String,
}

pub async fn users_index(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let now: Timestamp = laravel::now().into();
    let profiles = TelegramProfile::query()
        .order_by(TelegramProfile::id.desc())
        .limit(200)
        .get()
        .await?;
    let mut views = Vec::with_capacity(profiles.len());
    for profile in &profiles {
        let order_count = Order::query()
            .filter(Order::user_id.eq(profile.user_id))
            .count()
            .await?;
        let submission_count = Submission::query()
            .filter(Submission::user_id.eq(profile.user_id))
            .count()
            .await?;
        views.push(ProfileAdminView {
            id: profile.id,
            telegram_id: profile.telegram_id,
            display_name: profile.display_name(),
            username: profile.username.clone(),
            is_premium: profile.is_premium,
            is_banned: profile.is_banned,
            ban_status: profile.ban_status_display(now),
            ban_reason: profile.ban_reason.clone(),
            bot_blocked: profile.bot_blocked,
            order_count: order_count as i64,
            submission_count: submission_count as i64,
            joined: crate::services::telegram::fmt_timestamp(&profile.created_at, "%b %d, %Y %H:%M"),
        });
    }
    Ok(inertia::render("Admin/Users", props! { profiles => views }))
}

fn body_json(request: &Request) -> Option<serde_json::Value> {
    let raw = request.content()?;
    serde_json::from_slice(raw).ok()
}

/// POST {profile_ids: [...], action: ban|unban|suspend_1h|suspend_6h|
/// suspend_24h|suspend_7d} — the source admin actions, field for field.
pub async fn profiles_action(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let Some(data) = body_json(&request) else {
        return Ok(
            Response::new(json!({ "ok": false, "error": "Invalid JSON" }).to_string())
                .with_status(400)
                .with_header("content-type", "application/json"),
        );
    };
    let action = data["action"].as_str().unwrap_or_default();
    let ids: Vec<i64> = data["profile_ids"]
        .as_array()
        .map(|items| items.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();

    let now = laravel::now();
    let now_ts: Timestamp = now.clone().into();
    let mut updated = 0;
    for id in ids {
        let Some(mut profile) = TelegramProfile::find(id).await? else {
            continue;
        };
        match action {
            "ban" => {
                update!(profile {
                    is_banned: true,
                    ban_reason: "Banned by admin".to_string(),
                    banned_until: None::<Timestamp>,
                    banned_at: Some(now_ts),
                })
                .await?;
            }
            "unban" => {
                update!(profile {
                    is_banned: false,
                    ban_reason: String::new(),
                    banned_until: None::<Timestamp>,
                    banned_at: None::<Timestamp>,
                })
                .await?;
            }
            "suspend_1h" | "suspend_6h" | "suspend_24h" | "suspend_7d" => {
                let until = match action {
                    "suspend_1h" => now.clone() + 1.hours(),
                    "suspend_6h" => now.clone() + 6.hours(),
                    "suspend_24h" => now.clone() + 24.hours(),
                    _ => now.clone() + 7.days(),
                };
                update!(profile {
                    is_banned: true,
                    ban_reason: "Temporary suspension".to_string(),
                    banned_until: Some(until),
                    banned_at: Some(now_ts),
                })
                .await?;
            }
            _ => {
                return Ok(
                    Response::new(json!({ "ok": false, "error": "Unknown action" }).to_string())
                        .with_header("content-type", "application/json"),
                );
            }
        }
        updated += 1;
    }
    Ok(Response::new(json!({ "ok": true, "updated": updated }).to_string())
        .with_header("content-type", "application/json"))
}
