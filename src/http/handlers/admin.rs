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

use crate::models::{Coin, User};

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
