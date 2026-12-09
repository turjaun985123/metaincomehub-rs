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
use crate::models::{TelegramProfile, User};

/// Per-user row counts for one page of profiles in ONE grouped query
/// (audit P-H2), instead of two COUNT queries per rendered profile.
async fn grouped_user_counts(table: &str, user_ids: &[i64]) -> laravel::Result<std::collections::HashMap<i64, i64>> {
    if user_ids.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    let ids: Vec<i64> = user_ids.to_vec();
    let rows: Vec<(i64, i64)> = laravel::db::table(table)
        .select(("user_id", laravel::db::col("id").count().alias("total")))
        .filter(laravel::db::col("user_id").is_in(&ids))
        .group_by(["user_id"])
        .get::<(i64, i64)>()
        .await?;
    Ok(rows.into_iter().collect())
}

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

#[laravel::query]
pub struct UsersQuery {
    pub q: Option<String>,
    pub page: Option<i64>,
}

/// Users list with server-side search (user order 2026-12-09: "user
/// section e user search option nai"). `?q=` matches — partial,
/// case-insensitive — the profile's name, Telegram username,
/// telegram_id, and the linked account's name/email; `?page=` paginates
/// (20 per page) and the query is preserved across pages, following the
/// Orders changelist's established pattern.
pub async fn users_index(user: Authenticated<User>, Query(query): Query<UsersQuery>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let now: Timestamp = laravel::now().into();
    let page = query.page.unwrap_or(1).max(1);
    let per_page: i64 = 20;
    let q = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty());

    // Search + pagination run in SQL (audit P-H2). The text fields use
    // the builder's case-insensitive `contains`; the linked account's
    // name/email matches are resolved to user ids by a pluck query; a
    // digits-only query also matches the telegram_id as text (the
    // previous in-memory substring match on its decimal form).
    let matching_user_ids: Vec<i64> = match q {
        Some(q) => User::query()
            .filter(User::name.contains(q) | User::email.contains(q))
            .pluck(User::id)
            .await?
            .into_iter()
            .map(|id| id as i64)
            .collect(),
        None => Vec::new(),
    };
    let make_query = || {
        let mut builder = TelegramProfile::query().order_by(TelegramProfile::id.desc());
        if let Some(q) = q {
            let mut condition = TelegramProfile::username.contains(q)
                | TelegramProfile::first_name.contains(q)
                | TelegramProfile::last_name.contains(q)
                | TelegramProfile::user_id.is_in(matching_user_ids.clone());
            if q.chars().all(|c| c.is_ascii_digit()) {
                let pattern = format!("%{q}%");
                condition = condition | laravel::db::raw!("CAST(telegram_id AS TEXT) LIKE {pattern}");
            }
            builder = builder.filter(condition);
        }
        builder
    };
    let total = make_query().count().await? as i64;
    let pages = (total + per_page - 1) / per_page.max(1);
    let profiles = make_query()
        .offset(((page - 1) * per_page) as u64)
        .limit(per_page as u64)
        .get()
        .await?;

    let page_user_ids: Vec<i64> = profiles.iter().map(|p| p.user_id).collect();
    let order_counts = grouped_user_counts("orders", &page_user_ids).await?;
    let submission_counts = grouped_user_counts("submissions", &page_user_ids).await?;

    let mut views = Vec::with_capacity(profiles.len());
    for profile in &profiles {
        let order_count = order_counts.get(&profile.user_id).copied().unwrap_or(0);
        let submission_count = submission_counts.get(&profile.user_id).copied().unwrap_or(0);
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
            order_count,
            submission_count,
            joined: crate::services::telegram::fmt_timestamp(&profile.created_at, "%b %d, %Y %H:%M"),
        });
    }
    Ok(inertia::render(
        "Admin/Users",
        props! {
            profiles => views,
            total,
            page,
            pages,
            q => query.q.unwrap_or_default(),
        },
    ))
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
