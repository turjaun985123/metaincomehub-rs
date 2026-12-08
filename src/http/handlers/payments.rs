//! Payments: settings page + JSON APIs. Ported from `payments/views.py`.

use std::collections::{BTreeMap, HashSet};

use laravel::auth::Authenticated;
use laravel::http::Response;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::models::{GlobalPaymentMethod, Order, OrderPayment, Submission, SubmissionPayment, User, UserPaymentMethod};

fn json_response(status: u16, body: serde_json::Value) -> Response {
    Response::new(body.to_string())
        .with_status(status)
        .with_header("content-type", "application/json")
}

fn body_json(request: &Request) -> Option<serde_json::Value> {
    let raw = request.content()?;
    serde_json::from_slice(raw).ok()
}

#[derive(Serialize)]
struct GlobalView {
    id: i64,
    name: String,
}

#[derive(Serialize)]
struct SavedView {
    id: i64,
    global_method_id: i64,
    name: String,
    account_number: String,
    is_active: bool,
}

#[derive(Serialize)]
struct GroupView {
    account_number: String,
    global_method_ids: Vec<i64>,
}

/// Source `settings_page`: globals + saved methods grouped by number.
pub async fn settings(user: Authenticated<User>) -> laravel::Result<Page> {
    let globals = GlobalPaymentMethod::query()
        .filter(GlobalPaymentMethod::is_active.eq(true))
        .get()
        .await?;
    let saved = UserPaymentMethod::query()
        .filter(UserPaymentMethod::user_id.eq(user.id as i64))
        .get()
        .await?;
    let active_globals: Vec<&GlobalPaymentMethod> = globals.iter().collect();
    let saved_views: Vec<SavedView> = saved
        .iter()
        .filter(|m| active_globals.iter().any(|g| g.id == m.global_method_id))
        .map(|m| SavedView {
            id: m.id,
            global_method_id: m.global_method_id,
            name: active_globals
                .iter()
                .find(|g| g.id == m.global_method_id)
                .map(|g| g.name.clone())
                .unwrap_or_default(),
            account_number: m.account_number.clone(),
            is_active: m.is_active,
        })
        .collect();

    let mut grouped: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for method in &saved {
        grouped
            .entry(method.account_number.clone())
            .or_default()
            .push(method.global_method_id);
    }
    let grouped_views: Vec<GroupView> = grouped
        .into_iter()
        .map(|(account_number, global_method_ids)| GroupView {
            account_number,
            global_method_ids,
        })
        .collect();
    let global_views: Vec<GlobalView> = globals
        .iter()
        .map(|g| GlobalView {
            id: g.id,
            name: g.name.clone(),
        })
        .collect();

    Ok(inertia::render(
        "Payments/Settings",
        props! { global_methods => global_views, saved_methods => saved_views, grouped => grouped_views },
    ))
}

/// Source `api_list_methods`.
pub async fn api_list(user: Authenticated<User>) -> laravel::Result<Response> {
    let globals = GlobalPaymentMethod::query()
        .filter(GlobalPaymentMethod::is_active.eq(true))
        .get()
        .await?;
    let saved = UserPaymentMethod::query()
        .filter(UserPaymentMethod::user_id.eq(user.id as i64))
        .get()
        .await?;
    let methods: Vec<serde_json::Value> = globals
        .iter()
        .map(|g| {
            let mine = saved.iter().find(|s| s.global_method_id == g.id);
            json!({
                "id": g.id,
                "name": g.name,
                "user_account_number": mine.map(|m| m.account_number.clone()),
                "user_method_id": mine.map(|m| m.id),
                "is_saved_and_active": mine.map(|m| m.is_active).unwrap_or(false),
            })
        })
        .collect();
    Ok(json_response(200, json!({ "methods": methods })))
}

async fn upsert_method(
    user_id: i64,
    global_method_id: i64,
    account_number: &str,
    is_active: bool,
) -> laravel::Result<(UserPaymentMethod, bool)> {
    let existing = UserPaymentMethod::query()
        .filter(UserPaymentMethod::user_id.eq(user_id))
        .filter(UserPaymentMethod::global_method_id.eq(global_method_id))
        .first()
        .await?;
    match existing {
        Some(mut method) => {
            update!(method {
                account_number: account_number.to_string(),
                is_active,
            })
            .await?;
            Ok((method, false))
        }
        None => {
            let method = create!(UserPaymentMethod {
                user_id,
                global_method_id,
                account_number: account_number.to_string(),
                is_active,
            })
            .await?;
            Ok((method, true))
        }
    }
}

/// Source `api_save_method` (POST, JSON body).
pub async fn api_save(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let Some(data) = body_json(&request) else {
        return Ok(json_response(400, json!({ "error": "Invalid JSON" })));
    };
    let account_number = data["account_number"].as_str().unwrap_or_default().trim().to_string();
    if account_number.is_empty() {
        return Ok(json_response(400, json!({ "error": "Account number is required" })));
    }
    let Some(global_method_id) = data["global_method_id"].as_i64() else {
        return Ok(json_response(400, json!({ "error": "A payment method is required" })));
    };
    let is_active = data["is_active"].as_bool().unwrap_or(true);

    let global = GlobalPaymentMethod::query()
        .filter(GlobalPaymentMethod::id.eq(global_method_id))
        .filter(GlobalPaymentMethod::is_active.eq(true))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    let (method, created) = upsert_method(user.id as i64, global.id, &account_number, is_active).await?;
    Ok(json_response(
        200,
        json!({ "ok": true, "id": method.id, "created": created, "display_name": global.name }),
    ))
}

/// Source `api_delete_method` (POST).
pub async fn api_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let method = UserPaymentMethod::query()
        .filter(UserPaymentMethod::id.eq(id))
        .filter(UserPaymentMethod::user_id.eq(user.id as i64))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    method.delete().await?;
    Ok(json_response(200, json!({ "ok": true })))
}

/// Source `api_list_grouped`.
pub async fn api_list_grouped(user: Authenticated<User>) -> laravel::Result<Response> {
    let saved = UserPaymentMethod::query()
        .filter(UserPaymentMethod::user_id.eq(user.id as i64))
        .get()
        .await?;
    let mut grouped: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for method in &saved {
        grouped
            .entry(method.account_number.clone())
            .or_default()
            .push(method.global_method_id);
    }
    let grouped: Vec<serde_json::Value> = grouped
        .into_iter()
        .map(|(account_number, global_method_ids)| json!({ "account_number": account_number, "global_method_ids": global_method_ids }))
        .collect();
    Ok(json_response(200, json!({ "grouped": grouped })))
}

/// Source `api_batch_save` (POST, JSON body).
pub async fn api_batch_save(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let Some(data) = body_json(&request) else {
        return Ok(json_response(400, json!({ "error": "Invalid JSON" })));
    };
    let account_number = data["account_number"].as_str().unwrap_or_default().trim().to_string();
    if account_number.is_empty() {
        return Ok(json_response(400, json!({ "error": "Account number is required" })));
    }
    let Some(ids_value) = data.get("global_method_ids").filter(|v| v.is_array()) else {
        return Ok(json_response(
            400,
            json!({ "error": "global_method_ids must be a list" }),
        ));
    };
    let requested: Vec<i64> = ids_value
        .as_array()
        .map(|items| items.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    let old_account_number = data["old_account_number"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();

    let user_id = user.id as i64;
    if !old_account_number.is_empty() && old_account_number != account_number {
        let olds = UserPaymentMethod::query()
            .filter(UserPaymentMethod::user_id.eq(user_id))
            .filter(UserPaymentMethod::account_number.eq(old_account_number))
            .get()
            .await?;
        for old in olds {
            old.delete().await?;
        }
    }

    let globals = GlobalPaymentMethod::query()
        .filter(GlobalPaymentMethod::is_active.eq(true))
        .get()
        .await?;
    let valid: Vec<i64> = globals
        .iter()
        .filter(|g| requested.contains(&g.id))
        .map(|g| g.id)
        .collect();
    for global_id in &valid {
        upsert_method(user_id, *global_id, &account_number, true).await?;
    }

    // Remove methods that were unchecked for this number.
    let current = UserPaymentMethod::query()
        .filter(UserPaymentMethod::user_id.eq(user_id))
        .filter(UserPaymentMethod::account_number.eq(account_number.clone()))
        .get()
        .await?;
    for method in current {
        if !valid.contains(&method.global_method_id) {
            method.delete().await?;
        }
    }

    Ok(json_response(200, json!({ "ok": true })))
}

/// Source `api_batch_delete` (POST, JSON body).
pub async fn api_batch_delete(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let Some(data) = body_json(&request) else {
        return Ok(json_response(400, json!({ "error": "Invalid JSON" })));
    };
    let account_number = data["account_number"].as_str().unwrap_or_default().trim().to_string();
    if account_number.is_empty() {
        return Ok(json_response(400, json!({ "error": "Account number is required" })));
    }
    let rows = UserPaymentMethod::query()
        .filter(UserPaymentMethod::user_id.eq(user.id as i64))
        .filter(UserPaymentMethod::account_number.eq(account_number))
        .get()
        .await?;
    let deleted = rows.len() as i64;
    for row in rows {
        row.delete().await?;
    }
    Ok(json_response(200, json!({ "ok": true, "deleted": deleted })))
}

/// Source `api_used_methods`: today's Instagram submission payments plus
/// today's *pending* coin-order payments.
pub async fn api_used_methods(user: Authenticated<User>) -> laravel::Result<Response> {
    let user_id = user.id as i64;
    let today = laravel::now().date();
    let mut used: HashSet<i64> = HashSet::new();

    let submissions = Submission::query()
        .filter(Submission::user_id.eq(user_id))
        .filter(Submission::target_date.eq(today))
        .get()
        .await?;
    for submission in &submissions {
        let payments = SubmissionPayment::query()
            .filter(SubmissionPayment::submission_id.eq(submission.id))
            .get()
            .await?;
        for payment in payments {
            used.insert(payment.payment_method_id);
        }
    }

    // "Today" in the app timezone, as a [start, end) timestamp range.
    let now = laravel::now();
    let tz = now.time_zone().clone();
    let day_start: laravel::time::Timestamp = laravel::time::ZonedDateTime::new(today.at(0, 0, 0, 0), tz.clone())
        .expect("day start")
        .into();
    let day_end: laravel::time::Timestamp =
        laravel::time::ZonedDateTime::new(today.tomorrow().unwrap_or(today).at(0, 0, 0, 0), tz)
            .expect("day end")
            .into();
    let orders = Order::query()
        .filter(Order::user_id.eq(user_id))
        .filter(Order::status.eq(Order::STATUS_PENDING.to_string()))
        .get()
        .await?;
    for order in &orders {
        if order.created_at < day_start || order.created_at >= day_end {
            continue;
        }
        let payments = OrderPayment::query()
            .filter(OrderPayment::order_id.eq(order.id))
            .get()
            .await?;
        for payment in payments {
            used.insert(payment.payment_method_id);
        }
    }

    let mut ids: Vec<i64> = used.into_iter().collect();
    ids.sort_unstable();
    Ok(json_response(200, json!({ "used_method_ids": ids })))
}
