//! Custom admin panel (bespoke — NOT Django admin). This module starts
//! with the live-only coin-photo management; the full CRUD wave extends it.
//! Every handler requires an authenticated user with `is_admin`.

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::http::{Response, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::config::services::Telegram;
use crate::jobs::notify_order_statuses::NotifyOrderStatuses;
use crate::jobs::send_broadcast::SendBroadcast;
use crate::models::{Broadcast, BroadcastDelivery, Coin, TelegramProfile, User};
use crate::services::{broadcast, telegram};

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
    require_sender_token: bool,
    is_hidden: bool,
}

/// Coin photo management: list every coin with its current photo.
/// Hidden coins (user order 2026-12-09) are split into their own
/// `hidden_coins` prop so the page renders them in a separate section.
pub async fn coins_index(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let all = Coin::query().order_by(Coin::order.asc()).get().await?;
    let view = |coin: &Coin| AdminCoinView {
        id: coin.id,
        name: coin.name.clone(),
        is_active: coin.is_active,
        image_url: coin.image_url(),
        require_sender_token: coin.require_sender_token,
        is_hidden: coin.is_hidden,
    };
    let coins: Vec<AdminCoinView> = all.iter().filter(|coin| !coin.is_hidden).map(view).collect();
    let hidden_coins: Vec<AdminCoinView> = all.iter().filter(|coin| coin.is_hidden).map(view).collect();
    Ok(inertia::render("Admin/Coins", props! { coins, hidden_coins }))
}

#[laravel::input]
#[validate(anyone)]
pub struct CoinImageInput {
    pub image: Option<UploadedFile>,
}

fn back_to_coins(message: &str) -> laravel::Result<Response> {
    inertia::flash("error", message)?;
    Ok(Redirect::to("/admin/coins/").into_response())
}

/// Upload/replace a coin's photo (validated: sniffed image type, ≤ 5 MB).
/// Per user order 2026-12-09 the photo is NOT stored on local disk: the
/// bot sends it to Telegram Group 1 (`TELEGRAM_GROUP_CHAT_ID`) and only
/// the returned `file_id` (largest size) is saved in `image_file_id`.
/// On any Telegram failure the coin's previous photo state is untouched.
pub async fn coin_image_store(
    user: Authenticated<User>,
    telegram_config: Section<Telegram>,
    Params(id): Params<i64>,
    laravel::validation::Valid(input): laravel::validation::Valid<CoinImageInput>,
) -> laravel::Result<Response> {
    require_admin(&user)?;
    let mut coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;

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

    let Some(group_chat_id) = telegram_config.group_chat_id.as_deref().filter(|g| !g.is_empty()) else {
        return back_to_coins("Photo could not be uploaded to Telegram — the bot is not configured for Group 1.");
    };
    let bytes = file.bytes().await?;
    let file_name = if file.client_name().is_empty() {
        format!("coin-{}.{}", coin.id, file.extension().unwrap_or("jpg"))
    } else {
        file.client_name().to_string()
    };
    let mime = file.content_type().unwrap_or("image/jpeg").to_string();
    let file_id = telegram::send_photo(telegram_config.bot_token(), group_chat_id, bytes, &file_name, &mime).await?;
    let Some(file_id) = file_id else {
        return back_to_coins("Photo could not be uploaded to Telegram — please try again.");
    };

    // A replaced legacy local upload is cleaned up; the Group 1 message
    // carrying any previous Telegram photo simply stays in the group.
    if let Some(old) = coin.image_path.clone() {
        let _ = laravel::storage::disk("public")?.delete(&old).await;
    }
    update!(coin {
        image_file_id: Some(file_id),
        image_path: None::<String>,
    })
    .await?;

    inertia::flash("status", "Coin photo updated.")?;
    Ok(Redirect::to("/admin/coins/").into_response())
}

/// Remove a coin's photo (falls back to the fa-coins icon). Clears the
/// Telegram `file_id` and any legacy local file; the message already
/// posted in Group 1 is left as-is.
pub async fn coin_image_remove(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    let mut coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    if let Some(old) = coin.image_path.clone() {
        let _ = laravel::storage::disk("public")?.delete(&old).await;
    }
    update!(coin {
        image_file_id: None::<String>,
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
    /// The text rendered as preview HTML (telegram_format::to_html) —
    /// the same constructs Telegram receives via MarkdownV2.
    text_html: String,
    /// Token-safe proxy URL of the broadcast photo (workstream J).
    photo_url: Option<String>,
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
        text_html: crate::services::telegram_format::to_html(&item.text),
        photo_url: item
            .photo_file_id
            .as_ref()
            .map(|_| format!("/media/broadcasts/{}", item.id)),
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
    let audience_count = broadcast::audience_count().await?;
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
#[validate(anyone)]
pub struct BroadcastInput {
    pub text: Option<String>,
    pub photo: Option<UploadedFile>,
}

const BROADCAST_PHOTO_MAX_SIZE: u64 = 10 * 1024 * 1024;
/// Telegram's hard caption limit for photos.
const BROADCAST_CAPTION_MAX_CHARS: usize = 1024;

fn back_to_broadcast(message: &str) -> laravel::Result<Response> {
    inertia::flash("error", message)?;
    Ok(Redirect::to("/admin/broadcast/").into_response())
}

/// Compose → draft with preview + audience snapshot (explicit confirm is
/// the separate send action, like the bot flow). Photo broadcasts
/// (workstream J) upload the photo ONCE to Telegram Group 1 here and
/// store only the returned `file_id`; the text field is the caption.
pub async fn broadcast_store(
    user: Authenticated<User>,
    telegram_config: Section<Telegram>,
    laravel::validation::Valid(input): laravel::validation::Valid<BroadcastInput>,
) -> laravel::Result<Response> {
    require_admin(&user)?;
    let text = input.text.unwrap_or_default().trim().to_string();

    let Some(photo) = input.photo else {
        if text.is_empty() {
            return back_to_broadcast("Broadcast message cannot be empty.");
        }
        let created =
            broadcast::create_broadcast(Some(user.id as i64), 0, &text, Broadcast::STATUS_DRAFT, None).await?;
        return Ok(Redirect::to(format!("/admin/broadcast/{}/", created.id)).into_response());
    };

    if text.chars().count() > BROADCAST_CAPTION_MAX_CHARS {
        return back_to_broadcast("Photo caption must be 1024 characters or fewer.");
    }
    let is_image = photo.content_type().map(|ct| ct.starts_with("image/")).unwrap_or(false);
    if !is_image {
        return back_to_broadcast("Only image files are accepted for broadcast photos.");
    }
    if photo.size() > BROADCAST_PHOTO_MAX_SIZE {
        return back_to_broadcast("Broadcast photo must be under 10 MB.");
    }
    let Some(group_chat_id) = telegram_config.group_chat_id.as_deref().filter(|g| !g.is_empty()) else {
        return back_to_broadcast("Photo could not be uploaded to Telegram — the bot is not configured for Group 1.");
    };
    let bytes = photo.bytes().await?;
    let file_name = if photo.client_name().is_empty() {
        format!("broadcast.{}", photo.extension().unwrap_or("jpg"))
    } else {
        photo.client_name().to_string()
    };
    let mime = photo.content_type().unwrap_or("image/jpeg").to_string();
    let file_id = telegram::send_photo(telegram_config.bot_token(), group_chat_id, bytes, &file_name, &mime).await?;
    let Some(file_id) = file_id else {
        return back_to_broadcast("Photo could not be uploaded to Telegram — please try again.");
    };
    let created =
        broadcast::create_broadcast(Some(user.id as i64), 0, &text, Broadcast::STATUS_DRAFT, Some(file_id)).await?;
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
    // Only the shown deliveries' profiles (audit P-M3) — the page
    // renders at most 100 rows, never the whole profile table.
    let profile_ids: Vec<i64> = deliveries.iter().map(|d| d.telegram_profile_id).collect();
    let profiles = TelegramProfile::query()
        .filter(TelegramProfile::id.is_in(profile_ids))
        .get()
        .await?;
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

/// Confirm + queue a broadcast (the explicit send step). The claim is
/// one conditional update (audit B-H5): only the request that flips
/// the broadcast out of its sendable states dispatches the job — a
/// double-click or a duplicate request is a no-op.
pub async fn broadcast_send(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    let item = Broadcast::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    if !broadcast::claim_for_sending(item.id).await? {
        inertia::flash("error", "This broadcast can no longer be sent.")?;
        return Ok(Redirect::to(format!("/admin/broadcast/{}/", item.id)).into_response());
    }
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
            "image_url": coin.image_url(),
        })
        .to_string(),
    )
    .with_header("content-type", "application/json"))
}

// ── Dashboard ────────────────────────────────────────────────────────

/// Admin home: headline counts across the whole panel.
pub async fn dashboard(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    // Deep-analysis F4: order-status counts in ONE grouped query (was
    // three COUNTs), recent orders batch-loaded like the changelist
    // (was two queries per rendered row). 23 queries -> ~11.
    let status_rows: Vec<(String, i64)> = laravel::db::table("orders")
        .select(("status", laravel::db::col("id").count().alias("total")))
        .group_by(["status"])
        .get::<(String, i64)>()
        .await?;
    let status_count = |status: &str| {
        status_rows
            .iter()
            .find(|(name, _)| name == status)
            .map(|(_, total)| *total)
            .unwrap_or(0)
    };
    let stats = json!({
        "users": User::query().count().await?,
        "profiles": TelegramProfile::query().count().await?,
        "banned": TelegramProfile::query().filter(TelegramProfile::is_banned.eq(true)).count().await?,
        "coins": Coin::query().count().await?,
        "orders_pending": status_count(crate::models::Order::STATUS_PENDING),
        "orders_approved": status_count(crate::models::Order::STATUS_APPROVED),
        "orders_cancelled": status_count(crate::models::Order::STATUS_CANCELLED),
        "submissions": crate::models::Submission::query().count().await?,
        "broadcasts": Broadcast::query().count().await?,
        "broadcasts_sent": Broadcast::query().sum(Broadcast::sent_count).await?.unwrap_or(0),
    });
    // Recent activity: the five newest orders, rendered with the same
    // view as the Orders changelist (data already exposed there).
    let recent = crate::models::Order::query()
        .order_by(crate::models::Order::id.desc())
        .limit(5)
        .get()
        .await?;
    let coin_ids: Vec<i64> = recent.iter().map(|order| order.coin_id).collect();
    let recent_coins = Coin::query().filter(Coin::id.is_in(coin_ids)).get().await?;
    let user_ids: Vec<i64> = recent.iter().filter_map(|order| order.user_id).collect();
    let recent_profiles = TelegramProfile::query()
        .filter(TelegramProfile::user_id.is_in(user_ids))
        .get()
        .await?;
    let recent_orders: Vec<AdminOrderView> = recent
        .iter()
        .map(|order| order_view_loaded(order, &recent_coins, &recent_profiles))
        .collect();
    // The password-recovery card that used to sit here moved to its
    // own Security section (/admin/security/) — user order 2026-12-09.
    Ok(inertia::render("Admin/Dashboard", props! { stats, recent_orders }))
}

// ── Orders ───────────────────────────────────────────────────────────

#[derive(Serialize)]
struct AdminOrderView {
    id: i64,
    order_id: String,
    coin_name: String,
    username: String,
    sender_token: String,
    amount_k: String,
    total_amount: String,
    status: String,
    created_at: String,
    has_screenshot: bool,
    /// Workstream K: Telegram error from a failed group send ("" = ok).
    group_send_error: String,
    /// Decision D1: group-send marker — "sending" | "sent" | "failed"
    /// | "" (no screenshot / not attempted). Legacy rows derive it.
    group_send_state: String,
    /// When the background send started ("" when unknown) — a
    /// 'sending' marker with an old start time means the process
    /// died mid-send.
    group_send_started_at: String,
}

async fn order_view(order: &crate::models::Order) -> AdminOrderView {
    let coins = Coin::find(order.coin_id)
        .await
        .ok()
        .flatten()
        .into_iter()
        .collect::<Vec<_>>();
    let profiles = match order.user_id {
        Some(uid) => TelegramProfile::query()
            .filter(TelegramProfile::user_id.eq(uid))
            .get()
            .await
            .unwrap_or_default(),
        None => Vec::new(),
    };
    order_view_loaded(order, &coins, &profiles)
}

/// `order_view` against batch-loaded coins/profiles (audit P-H1): the
/// Orders changelist loads the page slice's relations in two queries
/// instead of two queries per rendered row.
fn order_view_loaded(order: &crate::models::Order, coins: &[Coin], profiles: &[TelegramProfile]) -> AdminOrderView {
    let coin = coins.iter().find(|c| c.id == order.coin_id);
    let username = match order.user_id {
        Some(uid) => profiles
            .iter()
            .find(|p| p.user_id == uid)
            .map(|p| p.display_name())
            .unwrap_or_else(|| order.telegram_username.clone()),
        None => order.telegram_username.clone(),
    };
    AdminOrderView {
        id: order.id,
        order_id: order.order_id.clone(),
        coin_name: coin.map(|c| c.name.clone()).unwrap_or_default(),
        username,
        sender_token: order.sender_token.clone(),
        amount_k: crate::models::format_k(&order.coin_amount_k()),
        total_amount: order.total_amount.to_string(),
        status: order.status.clone(),
        created_at: crate::services::telegram::fmt_timestamp(&order.created_at, "%b %d, %Y %H:%M"),
        has_screenshot: !order.screenshot_telegram_file_id.is_empty() || !order.screenshot_url.is_empty(),
        group_send_error: order.group_send_error.clone().unwrap_or_default(),
        group_send_state: order.group_send_display_state().to_string(),
        group_send_started_at: order
            .group_send_started_at
            .as_ref()
            .map(|at| crate::services::telegram::fmt_timestamp(at, "%b %d, %Y %H:%M"))
            .unwrap_or_default(),
    }
}

#[laravel::query]
pub struct OrdersQuery {
    pub status: Option<String>,
    pub q: Option<String>,
    pub page: Option<i64>,
}

/// Per-status order counts for the segmented filter header, computed
/// over the search-filtered set (so the active tab's count is `total`).
#[derive(Serialize)]
struct OrderCounts {
    all: i64,
    pending: i64,
    approved: i64,
    cancelled: i64,
}

/// Count orders in SQL for one (optional) status over the
/// search-filtered set (audit P-H1).
async fn count_orders(q: Option<&str>, status: Option<&str>) -> laravel::Result<i64> {
    let mut builder = crate::models::Order::query();
    if let Some(q) = q {
        builder = builder.filter(
            crate::models::Order::order_id.contains(q)
                | crate::models::Order::telegram_username.contains(q)
                | crate::models::Order::sender_token.contains(q),
        );
    }
    if let Some(status) = status {
        builder = builder.filter(crate::models::Order::status.eq(status.to_string()));
    }
    Ok(builder.count().await? as i64)
}

/// Source OrderAdmin changelist: card list, status filter, search,
/// 10 per page, newest first. Filtering, counting and pagination all
/// happen in SQL (audit P-H1); the text search uses the builder's
/// case-insensitive `contains` (LIKE / ILIKE), matching the previous
/// in-memory lowercase substring semantics.
pub async fn orders_index(user: Authenticated<User>, Query(query): Query<OrdersQuery>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let page = query.page.unwrap_or(1).max(1);
    let per_page: i64 = 10;
    let q = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let status_filter = query.status.as_deref().filter(|s| !s.is_empty());

    let counts = OrderCounts {
        all: count_orders(q, None).await?,
        pending: count_orders(q, Some(crate::models::Order::STATUS_PENDING)).await?,
        approved: count_orders(q, Some(crate::models::Order::STATUS_APPROVED)).await?,
        cancelled: count_orders(q, Some(crate::models::Order::STATUS_CANCELLED)).await?,
    };
    let total = match status_filter {
        Some(status) => count_orders(q, Some(status)).await?,
        None => counts.all,
    };
    let pages = (total + per_page - 1) / per_page.max(1);

    let mut builder = crate::models::Order::query().order_by(crate::models::Order::id.desc());
    if let Some(q) = q {
        builder = builder.filter(
            crate::models::Order::order_id.contains(q)
                | crate::models::Order::telegram_username.contains(q)
                | crate::models::Order::sender_token.contains(q),
        );
    }
    if let Some(status) = status_filter {
        builder = builder.filter(crate::models::Order::status.eq(status.to_string()));
    }
    let slice = builder
        .offset(((page - 1) * per_page) as u64)
        .limit(per_page as u64)
        .get()
        .await?;

    // Batch-load the slice's coins + profiles (two queries total).
    let coin_ids: Vec<i64> = slice.iter().map(|o| o.coin_id).collect();
    let coins = Coin::query().filter(Coin::id.is_in(coin_ids)).get().await?;
    let user_ids: Vec<i64> = slice.iter().filter_map(|o| o.user_id).collect();
    let profiles = TelegramProfile::query()
        .filter(TelegramProfile::user_id.is_in(user_ids))
        .get()
        .await?;
    let views: Vec<AdminOrderView> = slice.iter().map(|o| order_view_loaded(o, &coins, &profiles)).collect();

    Ok(inertia::render(
        "Admin/Orders",
        props! {
            orders => views,
            total,
            counts,
            page,
            pages,
            status_filter => query.status.unwrap_or_default(),
            q => query.q.unwrap_or_default(),
        },
    ))
}

/// Order detail with payments (source change form's order card).
pub async fn order_show(user: Authenticated<User>, Params(order_id): Params<String>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let order = crate::models::Order::query()
        .filter(crate::models::Order::order_id.eq(order_id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let view = order_view(&order).await;
    let payments = crate::models::OrderPayment::query()
        .filter(crate::models::OrderPayment::order_id.eq(order.id))
        .get()
        .await?;
    let globals = crate::models::GlobalPaymentMethod::query().get().await?;
    let payment_views: Vec<serde_json::Value> = payments
        .iter()
        .map(|p| {
            json!({
                "method_name": globals.iter().find(|g| g.id == p.payment_method_id).map(|g| g.name.clone()).unwrap_or_default(),
                "user_number": p.user_number,
                "amount": p.amount.to_string(),
            })
        })
        .collect();
    let screenshot_url = if view.has_screenshot {
        Some(format!("/coins/order/{}/screenshot/", order.order_id))
    } else {
        None
    };
    Ok(inertia::render(
        "Admin/OrderDetail",
        props! { order => view, payments => payment_views, screenshot_url },
    ))
}

fn body_json(request: &Request) -> Option<serde_json::Value> {
    let raw = request.content()?;
    serde_json::from_slice(raw).ok()
}

fn admin_json(status: u16, body: serde_json::Value) -> Response {
    Response::new(body.to_string())
        .with_status(status)
        .with_header("content-type", "application/json")
}

/// Source `order_quick_action` (coins/admin_views.py): POST JSON
/// {action: approve|cancel} at /admin/coins/order/<order_id>/quick-action/.
pub async fn order_quick_action(
    user: Authenticated<User>,
    telegram_config: Section<crate::config::services::Telegram>,
    Params(order_id): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    require_admin(&user)?;
    let Some(mut order) = crate::models::Order::query()
        .filter(crate::models::Order::order_id.eq(order_id))
        .first()
        .await?
    else {
        return Ok(admin_json(404, json!({ "ok": false, "error": "Order not found" })));
    };
    let action = body_json(&request)
        .and_then(|data| data["action"].as_str().map(str::to_string))
        .unwrap_or_default();
    let new_status = match action.as_str() {
        "approve" => crate::models::Order::STATUS_APPROVED,
        "cancel" => crate::models::Order::STATUS_CANCELLED,
        _ => return Ok(admin_json(200, json!({ "ok": false, "error": "Unknown action" }))),
    };
    // Only PENDING orders may transition (audit B-H2): a stale click
    // on an already-decided order changes nothing and sends no DM.
    // The conditional update makes the check atomic.
    let flipped = update!(crate::models::Order::query()
        .filter(crate::models::Order::id.eq(order.id))
        .filter(crate::models::Order::status.eq(crate::models::Order::STATUS_PENDING.to_string())) {
        status: new_status.to_string(),
    })
    .await?;
    if flipped == 0 {
        return Ok(admin_json(
            200,
            json!({
                "ok": false,
                "error": "Order is not pending",
                "new_status": order.status,
                "order_id": order.order_id,
            }),
        ));
    }
    order.status = new_status.to_string();
    let _ = crate::services::telegram::notify_order_status(telegram_config.bot_token(), &order).await;
    Ok(admin_json(
        200,
        json!({ "ok": true, "new_status": new_status, "order_id": order.order_id }),
    ))
}

/// Bulk approve/cancel for selected orders (source OrderAdmin actions);
/// every transitioned order notifies its seller — via the queue (audit
/// P-M7), so the request never waits on per-order Telegram round-trips.
pub async fn orders_bulk(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let Some(data) = body_json(&request) else {
        return Ok(admin_json(400, json!({ "ok": false, "error": "Invalid JSON" })));
    };
    let new_status = match data["action"].as_str() {
        Some("approve") => crate::models::Order::STATUS_APPROVED,
        Some("cancel") => crate::models::Order::STATUS_CANCELLED,
        _ => return Ok(admin_json(200, json!({ "ok": false, "error": "Unknown action" }))),
    };
    let ids: Vec<i64> = data["order_ids"]
        .as_array()
        .map(|items| items.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    // Only PENDING orders transition (audit B-H2); the reported count
    // is the number actually transitioned, and only those sellers are
    // notified.
    let mut transitioned: Vec<i64> = Vec::new();
    for id in ids {
        let flipped = update!(crate::models::Order::query()
            .filter(crate::models::Order::id.eq(id))
            .filter(crate::models::Order::status.eq(crate::models::Order::STATUS_PENDING.to_string())) {
            status: new_status.to_string(),
        })
        .await?;
        if flipped > 0 {
            transitioned.push(id);
        }
    }
    let updated = transitioned.len();
    if !transitioned.is_empty() {
        NotifyOrderStatuses {
            order_ids: transitioned,
        }
        .dispatch()
        .await?;
    }
    Ok(admin_json(200, json!({ "ok": true, "updated": updated })))
}

// ── Coins CRUD (with PriceTier / ReceiverAccount inlines) ────────────

#[derive(Serialize)]
struct TierFormView {
    /// Tier bounds are entered and shown in K (user order 2026-12-09),
    /// as exact decimal strings — never JS numbers, so 6dp survives.
    min_k: String,
    max_k: String,
    price_per_k: String,
}

#[derive(Serialize)]
struct ReceiverFormView {
    username: String,
    note: String,
}

#[derive(Serialize)]
struct CoinFormView {
    id: Option<i64>,
    name: String,
    description: String,
    is_active: bool,
    order: i64,
    require_sender_token: bool,
    sender_token_label: String,
    tiers: Vec<TierFormView>,
    receivers: Vec<ReceiverFormView>,
}

async fn coin_form_view(coin: &Coin) -> laravel::Result<CoinFormView> {
    let tiers = crate::models::PriceTier::query()
        .filter(crate::models::PriceTier::coin_id.eq(coin.id))
        .order_by(crate::models::PriceTier::min_amount.asc())
        .get()
        .await?;
    let receivers = crate::models::ReceiverAccount::query()
        .filter(crate::models::ReceiverAccount::coin_id.eq(coin.id))
        .get()
        .await?;
    Ok(CoinFormView {
        id: Some(coin.id),
        name: coin.name.clone(),
        description: coin.description.clone(),
        is_active: coin.is_active,
        order: coin.order,
        require_sender_token: coin.require_sender_token,
        sender_token_label: coin.sender_token_label.clone(),
        tiers: tiers
            .iter()
            .map(|t| TierFormView {
                min_k: t.min_k().normalized().to_string(),
                max_k: t.max_k().normalized().to_string(),
                price_per_k: t.price_per_k.to_string(),
            })
            .collect(),
        receivers: receivers
            .iter()
            .map(|r| ReceiverFormView {
                username: r.username.clone(),
                note: r.note.clone(),
            })
            .collect(),
    })
}

pub async fn coin_create_form(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let view = CoinFormView {
        id: None,
        name: String::new(),
        description: String::new(),
        is_active: true,
        order: 0,
        require_sender_token: false,
        sender_token_label: "Sender Username / Coupon Code".to_string(),
        tiers: vec![],
        receivers: vec![],
    };
    Ok(inertia::render("Admin/CoinEdit", props! { coin => view }))
}

pub async fn coin_edit_form(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let view = coin_form_view(&coin).await?;
    Ok(inertia::render("Admin/CoinEdit", props! { coin => view }))
}

#[laravel::input]
pub struct CoinFormInput {
    pub name: Option<String>,
    pub description: Option<String>,
    pub is_active: Option<String>,
    pub order: Option<String>,
    pub require_sender_token: Option<String>,
    pub sender_token_label: Option<String>,
    pub tiers_json: Option<String>,
    pub receivers_json: Option<String>,
}

/// Parse + validate the `tiers_json` payload (user order 2026-12-09).
/// Bounds are entered in K and may carry up to 6 decimal places; more
/// precision is rejected with a clear error (never silently rounded —
/// these are money-like inputs). There is no minimum tier start: the
/// add-tier form defaults the start to 1 (1K), but a start below 1K is
/// accepted and simply calculated as K (user clarification
/// 2026-12-09); the start must still be positive. Returns
/// `(min_raw, max_raw, price_per_k)` as exact
/// decimals — storage stays in raw coins (K × 1000), so 1.000001K is
/// stored as exactly 1000.001 raw.
fn parse_tier_inputs(
    raw: Option<&str>,
) -> Result<
    Vec<(
        laravel::numeric::Decimal,
        laravel::numeric::Decimal,
        laravel::numeric::Decimal,
    )>,
    String,
> {
    use laravel::numeric::Decimal;
    let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
        return Ok(vec![]);
    };
    // Malformed JSON is a validation error, never an empty list
    // (audit B-M12): the save replaces children wholesale, so a
    // silently-empty parse would delete every existing tier.
    let tiers: Vec<serde_json::Value> =
        serde_json::from_str(raw).map_err(|_| "Tiers payload is not valid JSON.".to_string())?;
    let mut parsed = Vec::with_capacity(tiers.len());
    for (i, tier) in tiers.iter().enumerate() {
        let n = i + 1;
        let field = |key: &str, label: &str| -> Result<Decimal, String> {
            let text = match &tier[key] {
                serde_json::Value::String(s) if !s.trim().is_empty() => s.trim().to_string(),
                serde_json::Value::Number(num) => num.to_string(),
                _ => return Err(format!("Tier {n}: {label} is required.")),
            };
            let value: Decimal = text
                .parse()
                .map_err(|_| format!("Tier {n}: {label} must be a number."))?;
            if value.fractional_digit_count() > 6 {
                return Err(format!("Tier {n}: {label} supports up to 6 decimal places."));
            }
            Ok(value)
        };
        let min_k = field("min_k", "the start (K)")?;
        let max_k = field("max_k", "the end (K)")?;
        let price = field("price_per_k", "the price per K")?;
        if min_k <= Decimal::default() {
            return Err(format!("Tier {n}: the start must be above 0."));
        }
        if max_k < min_k {
            return Err(format!("Tier {n}: the end cannot be below the start."));
        }
        if price < Decimal::default() {
            return Err(format!("Tier {n}: the price per K cannot be negative."));
        }
        let thousand = Decimal::from(1000);
        parsed.push((min_k * thousand.clone(), max_k * thousand, price));
    }
    Ok(parsed)
}

/// Parse + validate the `receivers_json` payload. Like tiers, a
/// malformed payload is an error (audit B-M12), never an empty list.
fn parse_receiver_inputs(raw: Option<&str>) -> Result<Vec<serde_json::Value>, String> {
    let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
        return Ok(vec![]);
    };
    serde_json::from_str(raw).map_err(|_| "Receivers payload is not valid JSON.".to_string())
}

async fn save_coin_children(
    coin_id: i64,
    tiers: &[(
        laravel::numeric::Decimal,
        laravel::numeric::Decimal,
        laravel::numeric::Decimal,
    )],
    receivers: &[serde_json::Value],
) -> laravel::Result<()> {
    // Replace tiers + receivers wholesale (inline-editing semantics).
    // Set-based deletes (audit P-M5): one statement each, not one
    // DELETE per row.
    crate::models::PriceTier::query()
        .filter(crate::models::PriceTier::coin_id.eq(coin_id))
        .delete()
        .await?;
    crate::models::ReceiverAccount::query()
        .filter(crate::models::ReceiverAccount::coin_id.eq(coin_id))
        .delete()
        .await?;
    for (min_amount, max_amount, price_per_k) in tiers {
        create!(crate::models::PriceTier {
            coin_id,
            min_amount: min_amount.clone(),
            max_amount: max_amount.clone(),
            price_per_k: price_per_k.clone(),
        })
        .await?;
    }
    for receiver in receivers {
        create!(crate::models::ReceiverAccount {
            coin_id,
            username: receiver["username"].as_str().unwrap_or_default().to_string(),
            note: receiver["note"].as_str().unwrap_or_default().to_string(),
        })
        .await?;
    }
    Ok(())
}

pub async fn coin_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: CoinFormInput = request.parse()?;
    let name = input.name.clone().unwrap_or_default().trim().to_string();
    if name.is_empty() {
        inertia::flash("error", "Coin name is required.")?;
        return Ok(Redirect::to("/admin/coins/new/").into_response());
    }
    let tiers = match parse_tier_inputs(input.tiers_json.as_deref()) {
        Ok(tiers) => tiers,
        Err(message) => {
            inertia::flash("error", message)?;
            return Ok(Redirect::to("/admin/coins/new/").into_response());
        }
    };
    let receivers = match parse_receiver_inputs(input.receivers_json.as_deref()) {
        Ok(receivers) => receivers,
        Err(message) => {
            inertia::flash("error", message)?;
            return Ok(Redirect::to("/admin/coins/new/").into_response());
        }
    };
    let coin = create!(Coin {
        name,
        description: input.description.clone().unwrap_or_default(),
        is_active: input.is_active.as_deref() == Some("true"),
        order: input.order.as_deref().and_then(|v| v.parse().ok()).unwrap_or(0),
        require_sender_token: input.require_sender_token.as_deref() == Some("true"),
        sender_token_label: input
            .sender_token_label
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Sender Username / Coupon Code".to_string()),
    })
    .await?;
    save_coin_children(coin.id, &tiers, &receivers).await?;
    inertia::flash("status", "Coin created.")?;
    Ok(Redirect::to("/admin/coins/").into_response())
}

pub async fn coin_update(
    user: Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    require_admin(&user)?;
    let mut coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let input: CoinFormInput = request.parse()?;
    let name = input.name.clone().unwrap_or_default().trim().to_string();
    if name.is_empty() {
        inertia::flash("error", "Coin name is required.")?;
        return Ok(Redirect::to(format!("/admin/coins/{id}/edit/")).into_response());
    }
    let tiers = match parse_tier_inputs(input.tiers_json.as_deref()) {
        Ok(tiers) => tiers,
        Err(message) => {
            inertia::flash("error", message)?;
            return Ok(Redirect::to(format!("/admin/coins/{id}/edit/")).into_response());
        }
    };
    let receivers = match parse_receiver_inputs(input.receivers_json.as_deref()) {
        Ok(receivers) => receivers,
        Err(message) => {
            inertia::flash("error", message)?;
            return Ok(Redirect::to(format!("/admin/coins/{id}/edit/")).into_response());
        }
    };
    update!(coin {
        name,
        description: input.description.clone().unwrap_or_default(),
        is_active: input.is_active.as_deref() == Some("true"),
        order: input.order.as_deref().and_then(|v| v.parse().ok()).unwrap_or(0),
        require_sender_token: input.require_sender_token.as_deref() == Some("true"),
        sender_token_label: input
            .sender_token_label
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Sender Username / Coupon Code".to_string()),
    })
    .await?;
    save_coin_children(id, &tiers, &receivers).await?;
    inertia::flash("status", "Coin updated.")?;
    Ok(Redirect::to("/admin/coins/").into_response())
}

/// Delete a coin and, mirroring Django's CASCADE, its tiers, receivers,
/// orders and order payments. Set-based deletes in FK order (audit
/// P-M5), chunked so the IN lists stay under SQLite's variable limit;
/// the whole cascade is one transaction.
pub async fn coin_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    let coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    laravel::db::transaction(async |_tx| {
        let order_ids: Vec<i64> = crate::models::Order::query()
            .filter(crate::models::Order::coin_id.eq(id))
            .pluck(crate::models::Order::id)
            .await?;
        for chunk in order_ids.chunks(500) {
            crate::models::OrderPayment::query()
                .filter(crate::models::OrderPayment::order_id.is_in(chunk))
                .delete()
                .await?;
        }
        crate::models::Order::query()
            .filter(crate::models::Order::coin_id.eq(id))
            .delete()
            .await?;
        save_coin_children(id, &[], &[]).await?;
        coin.clone().delete().await?;
        Ok(())
    })
    .await?;
    inertia::flash("status", "Coin deleted.")?;
    Ok(Redirect::to("/admin/coins/").into_response())
}

/// Source toggle-sender-token AJAX view: POST → {ok, value, label}.
/// Audit B-M9: the flip is a compare-and-swap — the conditional
/// update only lands if the stored value is still the one read, so
/// two concurrent clicks each flip exactly once instead of both
/// writing the same value.
pub async fn coin_toggle_sender_token(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    for _ in 0..5 {
        let coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
        let value = !coin.require_sender_token;
        let label = if coin.sender_token_label.is_empty() {
            "Sender Token".to_string()
        } else {
            coin.sender_token_label.clone()
        };
        let flipped = update!(Coin::query()
            .filter(Coin::id.eq(id))
            .filter(Coin::require_sender_token.eq(coin.require_sender_token)) {
            require_sender_token: value,
        })
        .await?;
        if flipped > 0 {
            return Ok(admin_json(200, json!({ "ok": true, "value": value, "label": label })));
        }
    }
    Ok(admin_json(
        409,
        json!({ "ok": false, "error": "Coin changed — try again" }),
    ))
}

/// Hide coin toggle (user order 2026-12-09), mirroring the
/// toggle-sender-token AJAX pattern: POST → {ok, value}. A hidden coin
/// leaves the public site entirely (like an inactive coin) and moves
/// to the admin list's "Hidden coins" section until unhidden.
/// Compare-and-swap flip (audit B-M9), same as the token toggle.
pub async fn coin_toggle_hidden(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    for _ in 0..5 {
        let coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
        let value = !coin.is_hidden;
        let flipped = update!(Coin::query()
            .filter(Coin::id.eq(id))
            .filter(Coin::is_hidden.eq(coin.is_hidden)) {
            is_hidden: value,
        })
        .await?;
        if flipped > 0 {
            return Ok(admin_json(200, json!({ "ok": true, "value": value })));
        }
    }
    Ok(admin_json(
        409,
        json!({ "ok": false, "error": "Coin changed — try again" }),
    ))
}

/// List-page reorder (user order 2026-12-09): POST JSON
/// `{coin_ids: [...]}` carrying the VISIBLE coins in their new order.
/// The submitted sequence replaces the visible subsequence of the
/// full list (sorted by the existing `order` column), so hidden coins
/// keep their exact slots; everything is then renumbered 0..n-1. The
/// Edit page's Order field writes the same column — last writer wins.
pub async fn coin_reorder(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let Some(data) = body_json(&request) else {
        return Ok(admin_json(400, json!({ "ok": false, "error": "Invalid JSON" })));
    };
    let submitted: Vec<i64> = data["coin_ids"]
        .as_array()
        .map(|items| items.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();

    // Audit B-M9: read-validate-write in ONE transaction with the
    // coin rows locked, so two concurrent reorders serialise instead
    // of interleaving into an order neither admin chose. (SQLite has
    // no row locks; its single writer plus transaction retries give
    // the same serialisation.)
    laravel::db::transaction_with_attempts(3, async |_tx| {
        let mut all = Coin::query()
            .order_by(Coin::order.asc())
            .lock_for_update()
            .get()
            .await?;
        // Deterministic merge base even if two coins share an order value.
        all.sort_by_key(|coin| (coin.order, coin.id));

        let visible_ids: Vec<i64> = all.iter().filter(|coin| !coin.is_hidden).map(|coin| coin.id).collect();
        let mut submitted_sorted = submitted.clone();
        submitted_sorted.sort_unstable();
        let mut visible_sorted = visible_ids.clone();
        visible_sorted.sort_unstable();
        if submitted_sorted != visible_sorted {
            return Ok(admin_json(
                200,
                json!({ "ok": false, "error": "Coin list changed — reload and try again" }),
            ));
        }

        let mut next = submitted.iter();
        let merged: Vec<i64> = all
            .iter()
            .map(|coin| {
                if coin.is_hidden {
                    coin.id
                } else {
                    *next.next().expect("visible counts checked")
                }
            })
            .collect();

        for (position, coin_id) in merged.iter().enumerate() {
            let coin = all.iter().find(|coin| coin.id == *coin_id).expect("merged from all");
            let new_order = position as i64;
            if coin.order != new_order {
                update!(Coin::query().filter(Coin::id.eq(*coin_id)) {
                    order: new_order,
                })
                .await?;
            }
        }
        Ok(admin_json(200, json!({ "ok": true })))
    })
    .await
}

/// Source CoinAdmin bulk actions: delete every approved (or cancelled)
/// order of the selected coins. Set-based deletes in FK order (audit
/// P-M5), chunked IN lists, one transaction.
pub async fn coins_delete_orders(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let Some(data) = body_json(&request) else {
        return Ok(admin_json(400, json!({ "ok": false, "error": "Invalid JSON" })));
    };
    let status = match data["status"].as_str() {
        Some(s @ ("approved" | "cancelled")) => s.to_string(),
        _ => return Ok(admin_json(200, json!({ "ok": false, "error": "Unknown status" }))),
    };
    let coin_ids: Vec<i64> = data["coin_ids"]
        .as_array()
        .map(|items| items.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    let deleted = laravel::db::transaction(async |_tx| {
        let mut order_ids: Vec<i64> = Vec::new();
        for chunk in coin_ids.chunks(500) {
            order_ids.extend(
                crate::models::Order::query()
                    .filter(crate::models::Order::coin_id.is_in(chunk))
                    .filter(crate::models::Order::status.eq(status.clone()))
                    .pluck(crate::models::Order::id)
                    .await?,
            );
        }
        let mut deleted = 0;
        for chunk in order_ids.chunks(500) {
            crate::models::OrderPayment::query()
                .filter(crate::models::OrderPayment::order_id.is_in(chunk))
                .delete()
                .await?;
            deleted += crate::models::Order::query()
                .filter(crate::models::Order::id.is_in(chunk))
                .delete()
                .await?;
        }
        Ok(deleted)
    })
    .await?;
    Ok(admin_json(
        200,
        json!({ "ok": true, "deleted": deleted, "coins": coin_ids.len() }),
    ))
}
