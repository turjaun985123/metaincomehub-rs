//! Custom admin panel (bespoke — NOT Django admin). This module starts
//! with the live-only coin-photo management; the full CRUD wave extends it.
//! Every handler requires an authenticated user with `is_admin`.

use laravel::auth::Authenticated;
use laravel::http::{Response, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::jobs::send_broadcast::SendBroadcast;
use crate::models::{Broadcast, BroadcastDelivery, Coin, TelegramProfile, User};
use crate::services::broadcast;
use laravel::queue::Queueable;

/// Coin photos: images only, at most 5 MB (port-chosen cap, PARITY.md).
const COIN_IMAGE_MAX_SIZE: u64 = 5 * 1024 * 1024;

fn require_admin(user: &Authenticated<User>) -> laravel::Result<()> {
    if user.is_admin {
        Ok(())
    } else {
        Err(laravel::abort(403))
    }
}

#[derive(Serialize)]
struct AdminCoinView {
    id: i64,
    name: String,
    is_active: bool,
    image_url: Option<String>,
}

/// Coin photo management: list every coin with its current photo.
pub async fn coins_index(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let coins = Coin::query().order_by(Coin::order.asc()).get().await?;
    let coins: Vec<AdminCoinView> = coins
        .iter()
        .map(|coin| AdminCoinView {
            id: coin.id,
            name: coin.name.clone(),
            is_active: coin.is_active,
            image_url: coin.image_path.as_ref().map(|path| format!("/storage/{path}")),
        })
        .collect();
    Ok(inertia::render("Admin/Coins", props! { coins }))
}

#[laravel::input]
pub struct CoinImageInput {
    pub image: Option<UploadedFile>,
}

fn back_to_coins(message: &str) -> laravel::Result<Response> {
    inertia::flash("error", message)?;
    Ok(Redirect::to("/admin/coins/").into_response())
}

/// Upload/replace a coin's photo (validated: sniffed image type, ≤ 5 MB;
/// stored on the public disk under `coins/`, served at `/storage/coins/…`).
pub async fn coin_image_store(
    user: Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    require_admin(&user)?;
    let mut coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let input: CoinImageInput = request.parse()?;

    let Some(file) = input.image else {
        return back_to_coins("Please choose an image file.");
    };
    let is_image = file.content_type().map(|ct| ct.starts_with("image/")).unwrap_or(false);
    if !is_image {
        return back_to_coins("Only image files are accepted for coin photos.");
    }
    if file.size() > COIN_IMAGE_MAX_SIZE {
        return back_to_coins("Coin photo must be under 5 MB.");
    }

    let stored = file.store("coins").disk("public").await?;
    if let Some(old) = coin.image_path.clone()
        && old != stored
    {
        let _ = laravel::storage::disk("public")?.delete(&old).await;
    }
    update!(coin {
        image_path: Some(stored),
    })
    .await?;

    inertia::flash("status", "Coin photo updated.")?;
    Ok(Redirect::to("/admin/coins/").into_response())
}

/// Remove a coin's photo (falls back to the fa-coins icon).
pub async fn coin_image_remove(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    let mut coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    if let Some(old) = coin.image_path.clone() {
        let _ = laravel::storage::disk("public")?.delete(&old).await;
    }
    update!(coin {
        image_path: None::<String>,
    })
    .await?;

    inertia::flash("status", "Coin photo removed.")?;
    Ok(Redirect::to("/admin/coins/").into_response())
}

#[derive(Serialize)]
struct BroadcastView {
    id: i64,
    text: String,
    status: String,
    total_count: i64,
    sent_count: i64,
    failed_count: i64,
    blocked_count: i64,
    sender: String,
    created_at: String,
}

async fn broadcast_view(item: &Broadcast) -> BroadcastView {
    let sender = match (item.sender_user_id, item.sender_telegram_id) {
        (Some(uid), _) => User::find(uid)
            .await
            .ok()
            .flatten()
            .map(|u| u.name)
            .unwrap_or_else(|| format!("user #{uid}")),
        (None, tg) if tg != 0 => format!("telegram {tg}"),
        _ => "—".to_string(),
    };
    BroadcastView {
        id: item.id,
        text: item.text.clone(),
        status: item.status.clone(),
        total_count: item.total_count,
        sent_count: item.sent_count,
        failed_count: item.failed_count,
        blocked_count: item.blocked_count,
        sender,
        created_at: crate::services::telegram::fmt_timestamp(&item.created_at, "%b %d, %Y %H:%M"),
    }
}

/// Broadcast compose page + history (live-only feature).
pub async fn broadcast_index(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let audience_count = broadcast::audience().await?.len() as i64;
    let items = Broadcast::query()
        .order_by(Broadcast::id.desc())
        .limit(20)
        .get()
        .await?;
    let mut history = Vec::with_capacity(items.len());
    for item in &items {
        history.push(broadcast_view(item).await);
    }
    Ok(inertia::render("Admin/Broadcast", props! { audience_count, history }))
}

#[laravel::input]
pub struct BroadcastInput {
    pub text: Option<String>,
}

/// Compose → draft with preview + audience snapshot (explicit confirm is
/// the separate send action, like the bot flow).
pub async fn broadcast_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: BroadcastInput = request.parse()?;
    let text = input.text.unwrap_or_default().trim().to_string();
    if text.is_empty() {
        inertia::flash("error", "Broadcast message cannot be empty.")?;
        return Ok(Redirect::to("/admin/broadcast/").into_response());
    }
    let created = broadcast::create_broadcast(Some(user.id), 0, &text, Broadcast::STATUS_DRAFT).await?;
    Ok(Redirect::to(format!("/admin/broadcast/{}/", created.id)).into_response())
}

/// Broadcast detail: live counters + delivery report.
pub async fn broadcast_show(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let item = Broadcast::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let view = broadcast_view(&item).await;

    let deliveries = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(id))
        .order_by(BroadcastDelivery::id.desc())
        .limit(100)
        .get()
        .await?;
    let profiles = TelegramProfile::query().get().await?;
    let delivery_views: Vec<serde_json::Value> = deliveries
        .iter()
        .map(|d| {
            let profile = profiles.iter().find(|p| p.id == d.telegram_profile_id);
            json!({
                "id": d.id,
                "chat_id": d.chat_id,
                "username": profile.map(|p| p.display_name()).unwrap_or_default(),
                "status": d.status,
                "attempts": d.attempts,
                "error": d.error,
            })
        })
        .collect();

    Ok(inertia::render(
        "Admin/BroadcastShow",
        props! { broadcast => view, deliveries => delivery_views },
    ))
}

/// Confirm + queue a broadcast (the explicit send step).
pub async fn broadcast_send(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    let mut item = Broadcast::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    if item.status != Broadcast::STATUS_DRAFT && item.status != Broadcast::STATUS_AWAITING_CONFIRMATION {
        inertia::flash("error", "This broadcast can no longer be sent.")?;
        return Ok(Redirect::to(format!("/admin/broadcast/{}/", item.id)).into_response());
    }
    update!(item {
        status: Broadcast::STATUS_QUEUED.to_string(),
    })
    .await?;
    SendBroadcast { broadcast_id: item.id }.dispatch().await?;
    inertia::flash("status", "Broadcast queued — sending has started.")?;
    Ok(Redirect::to(format!("/admin/broadcast/{}/", item.id)).into_response())
}

/// JSON view of one coin's public fields (used by tests + admin widgets).
pub async fn coin_json(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    let coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    Ok(Response::new(
        json!({
            "id": coin.id,
            "name": coin.name,
            "image_url": coin.image_path.as_ref().map(|path| format!("/storage/{path}")),
        })
        .to_string(),
    )
    .with_header("content-type", "application/json"))
}
