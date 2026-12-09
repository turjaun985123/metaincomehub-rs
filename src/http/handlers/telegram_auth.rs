//! `telegram_auth/views.py`: tg-login, profile, history.

use laravel::auth::{Auth, Authenticated};
use laravel::config::Section;
use laravel::cookie::{Cookie, SameSite};
use laravel::http::Response;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::config::services::Telegram;
use crate::models::{Order, ProcessedReport, Submission, TelegramProfile, User};
use crate::services::telegram;

#[laravel::input]
pub struct TgLoginInput {
    pub init_data: Option<String>,
    pub next: Option<String>,
}

fn json_response(status: u16, body: serde_json::Value) -> Response {
    Response::new(body.to_string())
        .with_status(status)
        .with_header("content-type", "application/json")
}

fn tg_cookie(token: &str, secure: bool) -> Cookie {
    Cookie::new("tg_web_check", token)
        .max_age(300.seconds())
        .path("/")
        .same_site(SameSite::Lax)
        .secure(secure)
        .http_only(false)
}

/// Source `tg_login`: JSON callers get JSON, form posts get a redirect;
/// both receive the session login + the `tg_web_check` cookie (300s,
/// refreshed by Telegram WebView JS every 30s in the source base template).
pub async fn tg_login(
    auth: Auth<User>,
    session: Session,
    telegram_config: Section<Telegram>,
    request: Request,
) -> laravel::Result<Response> {
    let is_json = request
        .header("content-type")
        .is_some_and(|ct| ct.contains("application/json"));
    let secure = laravel::config().app.url.starts_with("https://");

    let input: TgLoginInput = match request.parse() {
        Ok(input) => input,
        Err(_) => {
            return Ok(if is_json {
                json_response(400, json!({ "ok": false, "error": "Invalid JSON" }))
            } else {
                Redirect::to("/require-telegram/").into_response()
            });
        }
    };

    let Some(init_data) = input.init_data.filter(|s| !s.is_empty()) else {
        return Ok(if is_json {
            json_response(400, json!({ "ok": false, "error": "Missing init_data" }))
        } else {
            Redirect::to("/require-telegram/").into_response()
        });
    };

    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let Some(user_data) = telegram::verify_init_data(&init_data, telegram_config.bot_token(), now_unix) else {
        return Ok(if is_json {
            json_response(403, json!({ "ok": false, "error": "Invalid or expired init data" }))
        } else {
            Redirect::to("/require-telegram/").into_response()
        });
    };

    let (user, _profile, created) = telegram::get_or_create_telegram_user(&user_data).await?;
    auth.login(&user).await?;

    let tg_token = laravel::str::random(48);
    session.put("tg_web_token", &tg_token);

    let display_name = if !user_data.username.is_empty() {
        user_data.username.clone()
    } else {
        user_data.first_name.clone()
    };

    Ok(if is_json {
        json_response(
            200,
            json!({
                "ok": true,
                "created": created,
                "tg_web_token": tg_token,
                "user": { "id": user_data.id, "display_name": display_name },
            }),
        )
        .with_cookie(tg_cookie(&tg_token, secure))
    } else {
        // Audit S-F6: `next` is honoured only for local paths —
        // anything else (external URLs, protocol-relative `//…`)
        // falls back to `/`, closing the post-login open redirect.
        let next = input
            .next
            .as_deref()
            .filter(|n| n.starts_with('/') && !n.starts_with("//"))
            .unwrap_or("/");
        Redirect::to(next)
            .with_cookie(tg_cookie(&tg_token, secure))
            .into_response()
    })
}

/// Source `profile`: profile + order/submission counts.
pub async fn profile(user: Authenticated<User>) -> laravel::Result<Page> {
    let profile = TelegramProfile::query()
        .filter(TelegramProfile::user_id.eq(user.id as i64))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("telegram profile missing"))?;

    let orders_count = Order::query().filter(Order::user_id.eq(user.id as i64)).count().await?;
    let submissions_count = Submission::query()
        .filter(Submission::user_id.eq(user.id as i64))
        .count()
        .await?;

    Ok(inertia::render(
        "Telegram/Profile",
        props! { profile, orders_count, submissions_count },
    ))
}

/// Source `history`: orders paginated 3/page (newest first), submissions
/// (latest 100) grouped by (session, target_date) with report-processed flags.
pub async fn history(user: Authenticated<User>) -> laravel::Result<Page> {
    let orders = Order::query()
        .filter(Order::user_id.eq(user.id as i64))
        .order_by(Order::created_at.desc())
        .paginate(3)
        .await?;

    // The original history template shows each order's coin name
    // (`order.coin.name`); the paginated orders only carry `coin_id`, so
    // share the id → name map alongside (design parity, additive prop).
    let coin_names: std::collections::HashMap<i64, String> = crate::models::Coin::query()
        .get()
        .await?
        .into_iter()
        .map(|c| (c.id, c.name))
        .collect();

    let submissions = Submission::query()
        .filter(Submission::user_id.eq(user.id as i64))
        .order_by(Submission::submitted_at.desc())
        .limit(100)
        .get()
        .await?;

    let session_titles: std::collections::HashMap<i64, String> = crate::models::SubmissionSession::query()
        .get()
        .await?
        .into_iter()
        .map(|s| (s.id, s.title))
        .collect();

    let reports = ProcessedReport::query().get().await?;
    let report_keys: std::collections::HashSet<(i64, String)> = reports
        .iter()
        .map(|r| (r.session_id, r.target_date.to_string()))
        .collect();

    #[derive(serde::Serialize)]
    struct Group {
        session_title: String,
        session_id: i64,
        target_date: String,
        total_ids: i64,
        total_ok: i64,
        file_count: i64,
        report_processed: bool,
    }

    let mut groups: Vec<Group> = Vec::new();
    for sub in &submissions {
        let date = sub.target_date.to_string();
        if let Some(group) = groups
            .iter_mut()
            .find(|g| g.session_id == sub.session_id && g.target_date == date)
        {
            group.total_ids += sub.id_count;
            group.total_ok += sub.ok_count;
            group.file_count += 1;
        } else {
            groups.push(Group {
                session_title: session_titles.get(&sub.session_id).cloned().unwrap_or_default(),
                session_id: sub.session_id,
                target_date: date,
                total_ids: sub.id_count,
                total_ok: sub.ok_count,
                file_count: 1,
                report_processed: false,
            });
        }
    }
    groups.sort_by(|a, b| b.target_date.cmp(&a.target_date));
    for group in &mut groups {
        group.report_processed =
            group.total_ok > 0 || report_keys.contains(&(group.session_id, group.target_date.clone()));
    }

    Ok(inertia::render(
        "Telegram/History",
        props! { orders, submission_groups => groups, coin_names },
    ))
}
