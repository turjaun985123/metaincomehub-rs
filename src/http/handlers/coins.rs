//! `coins/views.py` + `coins/telegram_webhook.py`: store pages, order
//! submit pipeline, price calculator, order search, screenshot proxy and
//! the Telegram webhook (approve/reject callbacks).

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::http::{Response, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::config::services::Telegram;
use crate::models::{
    Coin, GlobalPaymentMethod, Order, OrderPayment, PriceTier, ReceiverAccount, TelegramProfile, User,
    UserPaymentMethod, generate_order_id,
};
use crate::services::telegram::{self, OrderMessageParts};

const SCREENSHOT_MAX_SIZE: usize = 10 * 1024 * 1024;

fn json_response(status: u16, body: serde_json::Value) -> Response {
    Response::new(body.to_string())
        .with_status(status)
        .with_header("content-type", "application/json")
}

fn decimal_f64(value: &Decimal) -> f64 {
    value.to_string().parse::<f64>().unwrap_or(0.0)
}

#[derive(Serialize)]
struct TierView {
    id: i64,
    /// Raw bounds as numbers for the order form's client-side tier
    /// matching (preview only — the server recalculates exactly).
    min_amount: f64,
    max_amount: f64,
    /// Exact K bounds as trimmed decimal strings (display).
    min_k: String,
    max_k: String,
    price_per_k: String,
    price_per_k_value: f64,
    display_range: String,
}

impl From<&PriceTier> for TierView {
    fn from(tier: &PriceTier) -> Self {
        Self {
            id: tier.id,
            min_amount: tier.min_amount.to_f64().unwrap_or(0.0),
            max_amount: tier.max_amount.to_f64().unwrap_or(0.0),
            min_k: tier.min_k().normalized().to_string(),
            max_k: tier.max_k().normalized().to_string(),
            price_per_k: tier.price_per_k.to_string(),
            price_per_k_value: decimal_f64(&tier.price_per_k),
            display_range: tier.display_range(),
        }
    }
}

#[derive(Serialize)]
struct ReceiverView {
    id: i64,
    username: String,
    note: String,
}

#[derive(Serialize)]
struct CoinView {
    id: i64,
    name: String,
    description: String,
    require_sender_token: bool,
    sender_token_label: String,
    /// Live-only feature: URL of the custom coin photo (Telegram media
    /// proxy, or a legacy `/storage/...` local upload).
    image_url: Option<String>,
    tiers: Vec<TierView>,
    receiver_accounts: Vec<ReceiverView>,
}

async fn coin_views(coins: &[Coin]) -> laravel::Result<Vec<CoinView>> {
    // Batch-load every coin's tiers + receivers in two queries total
    // (deep-analysis F3; was two sequential queries per coin).
    let coin_ids: Vec<i64> = coins.iter().map(|coin| coin.id).collect();
    let all_tiers = PriceTier::query()
        .filter(PriceTier::coin_id.is_in(coin_ids.clone()))
        .order_by(PriceTier::min_amount.asc())
        .get()
        .await?;
    let all_receivers = ReceiverAccount::query()
        .filter(ReceiverAccount::coin_id.is_in(coin_ids))
        .get()
        .await?;
    let mut views = Vec::with_capacity(coins.len());
    for coin in coins {
        let tiers: Vec<&PriceTier> = all_tiers.iter().filter(|tier| tier.coin_id == coin.id).collect();
        let receivers: Vec<&ReceiverAccount> = all_receivers
            .iter()
            .filter(|receiver| receiver.coin_id == coin.id)
            .collect();
        views.push(CoinView {
            id: coin.id,
            name: coin.name.clone(),
            description: coin.description.clone(),
            require_sender_token: coin.require_sender_token,
            sender_token_label: coin.sender_token_label.clone(),
            image_url: coin.image_url(),
            tiers: tiers.iter().map(|tier| TierView::from(*tier)).collect(),
            receiver_accounts: receivers
                .iter()
                .map(|r| ReceiverView {
                    id: r.id,
                    username: r.username.clone(),
                    note: r.note.clone(),
                })
                .collect(),
        });
    }
    Ok(views)
}

/// The coin as the public site may see it: active and not hidden.
/// Hidden coins (user order 2026-12-09) behave exactly like inactive
/// ones on every public surface — detail, calculate and ordering all
/// resolve through here.
async fn active_coin(id: i64) -> laravel::Result<Coin> {
    Coin::query()
        .filter(Coin::id.eq(id))
        .filter(Coin::is_active.eq(true))
        .filter(Coin::is_hidden.eq(false))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

async fn tier_for(coin_id: i64, amount: Decimal) -> laravel::Result<Option<PriceTier>> {
    PriceTier::query()
        .filter(PriceTier::coin_id.eq(coin_id))
        .filter(PriceTier::min_amount.le(amount.clone()))
        .filter(PriceTier::max_amount.ge(amount))
        .order_by(PriceTier::min_amount.asc())
        .first()
        .await
}

/// Source `coins_home`: active coins ordered by display order, with tiers
/// and receiver accounts.
pub async fn index(_user: Authenticated<User>) -> laravel::Result<Page> {
    let coins = Coin::query()
        .filter(Coin::is_active.eq(true))
        .filter(Coin::is_hidden.eq(false))
        .order_by(Coin::order.asc())
        .get()
        .await?;
    let coins = coin_views(&coins).await?;
    Ok(inertia::render("Coins/Home", props! { coins }))
}

/// Source `coin_detail`.
pub async fn detail(_user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    let coin = active_coin(id).await?;
    let coins = coin_views(&[coin]).await?;
    let coin = coins.into_iter().next().ok_or_else(|| laravel::abort(404))?;
    Ok(inertia::render("Coins/Detail", props! { coin }))
}

#[derive(Serialize)]
struct SavedMethodView {
    id: i64,
    global_method_id: i64,
    account_number: String,
    display_name: String,
}

async fn saved_methods(user_id: i64) -> laravel::Result<Vec<(UserPaymentMethod, GlobalPaymentMethod)>> {
    let methods = UserPaymentMethod::query()
        .filter(UserPaymentMethod::user_id.eq(user_id))
        .filter(UserPaymentMethod::is_active.eq(true))
        .get()
        .await?;
    let globals = GlobalPaymentMethod::query()
        .filter(GlobalPaymentMethod::is_active.eq(true))
        .get()
        .await?;
    let mut out = Vec::new();
    for method in methods {
        if let Some(global) = globals.iter().find(|g| g.id == method.global_method_id) {
            out.push((method, global.clone()));
        }
    }
    out.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    Ok(out)
}

/// Source `order_form`: saved payment methods only + the Telegram identity.
pub async fn order_form(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    let coin = active_coin(id).await?;
    let coins = coin_views(&[coin]).await?;
    let coin = coins.into_iter().next().ok_or_else(|| laravel::abort(404))?;

    let saved = saved_methods(user.id as i64).await?;
    let saved_methods: Vec<SavedMethodView> = saved
        .iter()
        .map(|(method, global)| SavedMethodView {
            id: method.id,
            global_method_id: method.global_method_id,
            account_number: method.account_number.clone(),
            display_name: global.name.clone(),
        })
        .collect();

    let profile = crate::models::profile_for_user(user.id as i64).await?;

    Ok(inertia::render(
        "Coins/OrderForm",
        props! { coin, saved_methods, profile },
    ))
}

#[laravel::query]
pub struct CalculateQuery {
    pub coin_id: Option<String>,
    pub amount: Option<String>,
}

/// Source `calculate_price`: every failure is a 400 JSON error.
pub async fn calculate(_user: Authenticated<User>, Query(query): Query<CalculateQuery>) -> laravel::Result<Response> {
    let bad = |msg: &str| json_response(400, json!({ "error": msg }));

    let Some(coin_id) = query.coin_id.as_deref().and_then(|v| v.parse::<i64>().ok()) else {
        return Ok(bad("coin_id is required and must be an integer"));
    };
    let amount: Decimal = query.amount.as_deref().unwrap_or("0").parse().unwrap_or_default();

    let Ok(coin) = active_coin(coin_id).await else {
        return Ok(bad("No Coin matches the given query."));
    };

    let Some(tier) = tier_for(coin.id, amount.clone()).await? else {
        return Ok(bad("Amount out of range"));
    };

    let price_per_k = decimal_f64(&tier.price_per_k);
    let tier_label = tier.display_range();
    let total = amount / Decimal::from(1000) * tier.price_per_k;
    Ok(json_response(
        200,
        json!({
            "total": decimal_f64(&total),
            "price_per_k": price_per_k,
            "tier_label": tier_label,
        }),
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct SubmitOrderInput {
    pub telegram_username: Option<String>,
    pub sender_token: Option<String>,
    pub coin_amount: Option<String>,
    pub total_amount: Option<String>,
    pub payment_data: Option<String>,
    pub screenshot: Option<UploadedFile>,
}

/// Audit B-H4a: the screenshot-hash UNIQUE constraint is the dedup
/// backstop behind the check-then-insert pre-check in `submit_order`.
/// Both drivers name the column in their constraint error (SQLite:
/// "UNIQUE constraint failed: orders.screenshot_hash"; PostgreSQL:
/// "duplicate key value violates unique constraint
/// \"orders_screenshot_hash_key\""), so a conflict is recognised by
/// the column name and mapped to the same friendly outcome as the
/// pre-check, never a 500.
pub fn is_screenshot_hash_conflict(error: &laravel::Error) -> bool {
    error.to_string().to_lowercase().contains("screenshot_hash")
}

fn back_to_form(coin_id: i64, message: &str) -> laravel::Result<Response> {
    inertia::flash("error", message)?;
    Ok(Redirect::to(format!("/coins/{coin_id}/order/")).into_response())
}

/// Source `submit_order`.
pub async fn submit_order(
    user: Authenticated<User>,
    telegram_config: Section<Telegram>,
    Params(id): Params<i64>,
    laravel::validation::Valid(input): laravel::validation::Valid<SubmitOrderInput>,
) -> laravel::Result<Response> {
    let coin = active_coin(id).await?;

    // Identity from the verified Telegram session.
    let profile = crate::models::profile_for_user(user.id as i64).await?;
    let telegram_username = match &profile {
        Some(profile) if !profile.username.is_empty() => format!("@{}", profile.username.trim_start_matches('@')),
        Some(profile) => profile.display_name(),
        None => input
            .telegram_username
            .clone()
            .unwrap_or_default()
            .trim()
            .trim_start_matches('@')
            .to_string(),
    };

    let sender_token = input.sender_token.clone().unwrap_or_default().trim().to_string();
    if coin.require_sender_token && sender_token.is_empty() {
        return back_to_form(
            id,
            &format!("\"{}\" is required for this coin.", coin.sender_token_label),
        );
    }

    // Audit B-H1: parse the K amount as exact Decimal and scale to
    // raw coins in Decimal — through f64, 2.675K degraded to 2674 raw
    // and a 1.000001K tier start was unbuyable at its own start.
    let coin_amount_k: Decimal = input
        .coin_amount
        .as_deref()
        .and_then(|v| v.parse().ok())
        .unwrap_or_default();
    let coin_amount = coin_amount_k * Decimal::from(1000);

    // Screenshot hash + duplicate check.
    let mut screenshot: Option<(Vec<u8>, String, String)> = None;
    let mut screenshot_hash: Option<String> = None;
    if let Some(file) = &input.screenshot {
        if file.size() > SCREENSHOT_MAX_SIZE as u64 {
            return back_to_form(id, "Screenshot must be under 10 MB.");
        }
        let bytes = file.bytes().await?;
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let duplicate = Order::query()
            .filter(Order::screenshot_hash.eq(hash.clone()))
            .first()
            .await?;
        if duplicate.is_some() {
            return back_to_form(
                id,
                "This screenshot has already been submitted. Please take a new screenshot.",
            );
        }
        screenshot_hash = Some(hash);
        screenshot = Some((
            bytes,
            file.client_name().to_string(),
            file.client_content_type().unwrap_or("image/png").to_string(),
        ));
    }

    // Tier validation + server-side total recalculation.
    let Some(tier) = tier_for(coin.id, coin_amount.clone()).await? else {
        return back_to_form(id, "Coin amount is outside the allowed range.");
    };
    let recalc_total = coin_amount.clone() / Decimal::from(1000) * tier.price_per_k;
    let posted_total: Decimal = input
        .total_amount
        .as_deref()
        .and_then(|v| v.parse().ok())
        .unwrap_or_default();
    let total_amount = if recalc_total != posted_total {
        recalc_total
    } else {
        posted_total
    };

    // Create the order (retry on order_id collision, like the source save()).
    let mut order: Option<Order> = None;
    for _ in 0..5 {
        let candidate = create!(Order {
            order_id: generate_order_id(),
            coin_id: coin.id,
            telegram_username: telegram_username.clone(),
            user_id: Some(user.id as i64),
            sender_token: sender_token.clone(),
            coin_amount: coin_amount.clone(),
            total_amount: total_amount.clone(),
            screenshot_hash: screenshot_hash.clone(),
            status: Order::STATUS_PENDING.to_string(),
        })
        .await;
        match candidate {
            Ok(created) => {
                order = Some(created);
                break;
            }
            Err(error) if is_screenshot_hash_conflict(&error) => {
                // Lost the dedup race between the pre-check and the
                // insert: the UNIQUE backstop caught a duplicate
                // screenshot — same friendly outcome as the pre-check.
                return back_to_form(
                    id,
                    "This screenshot has already been submitted. Please take a new screenshot.",
                );
            }
            Err(_) => continue,
        }
    }
    let order = order.ok_or_else(|| laravel::Error::msg("could not allocate an order id"))?;

    // Order payments from the selected saved methods.
    #[derive(serde::Deserialize)]
    struct PaymentEntry {
        saved_method_id: Option<i64>,
        account_number: Option<String>,
        amount: Option<serde_json::Value>,
    }
    let payment_data: Vec<PaymentEntry> = input
        .payment_data
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_default();
    let saved = saved_methods(user.id as i64).await?;
    let mut message_payments: Vec<(String, String)> = Vec::new();
    for entry in &payment_data {
        let (Some(saved_id), Some(account_number)) = (entry.saved_method_id, entry.account_number.clone()) else {
            continue;
        };
        let account_number = account_number.trim().to_string();
        if account_number.is_empty() {
            continue;
        }
        let Some((_, global)) = saved.iter().find(|(method, _)| method.id == saved_id) else {
            continue;
        };
        let amount: Decimal = entry
            .amount
            .as_ref()
            .and_then(|v| match v {
                serde_json::Value::String(s) => s.parse().ok(),
                serde_json::Value::Number(n) => n.to_string().parse().ok(),
                _ => None,
            })
            .unwrap_or_else(|| total_amount.clone());
        create!(OrderPayment {
            order_id: order.id,
            payment_method_id: global.id,
            user_number: account_number.clone(),
            amount,
            is_global: true,
        })
        .await?;
        message_payments.push((global.name.clone(), account_number));
    }

    // Telegram group notification — only when a screenshot was
    // uploaded (source behaviour). Decision D1 (user-approved
    // 2026-12-11, reversing Workstream K's inline await): the order
    // and payment rows are committed, so respond first and run the
    // group send in a background task holding the screenshot bytes
    // in memory only (never on disk — the user's main rule). The
    // 'sending' marker is persisted BEFORE the response and resolved
    // to 'sent'/'failed' by the background task; if the process dies
    // mid-send the marker stays on 'sending' in the admin panel, so
    // the loss is visible instead of silent. The order itself is
    // never rolled back by a Telegram failure.
    if let Some(screenshot) = screenshot {
        let parts = OrderMessageParts {
            order_id: order.order_id.clone(),
            telegram_username: order.telegram_username.clone(),
            user_telegram_id: profile.as_ref().map(|p| p.telegram_id),
            coin_name: coin.name.clone(),
            sender_token: order.sender_token.clone(),
            sender_token_label: coin.sender_token_label.clone(),
            coin_amount: order.coin_amount.clone(),
            total_amount: order.total_amount.to_string(),
            status: order.status.clone(),
            created_at: order.created_at,
            payments: message_payments,
        };
        let bot_token = telegram_config.bot_token().to_string();
        let group_chat_id = telegram_config.group_chat_id.clone().unwrap_or_default();

        let mut marked = order.clone();
        if let Err(error) = laravel::model::update!(marked {
            group_send_state: Order::GROUP_SEND_SENDING.to_string(),
            group_send_started_at: Some::<laravel::time::Timestamp>(laravel::now().into()),
        })
        .await
        {
            tracing::error!(
                order_id = %order.order_id,
                %error,
                "could not persist the group-send 'sending' marker"
            );
        }

        let order_pk = order.id;
        let order_code = order.order_id.clone();
        let spawned = laravel::task::background(async move {
            deliver_order_screenshot(order_pk, order_code, bot_token, group_chat_id, parts, screenshot).await
        });
        if let Err(error) = spawned {
            // The application is shutting down and refused the work:
            // the bytes are gone with the dropped future, so resolve
            // the marker to failed with the reason instead of leaving
            // it on 'sending' forever.
            tracing::error!(
                order_id = %order.order_id,
                %error,
                "background group send could not start"
            );
            resolve_group_send(
                order.id,
                &order.order_id,
                Err(format!("background send could not start: {error}")),
            )
            .await;
        }
    }

    Ok(Redirect::to(format!("/coins/order/{}/success/", order.order_id)).into_response())
}

/// Decision D1 background half: send the screenshot to the Telegram
/// group and resolve the order's 'sending' marker. The send runs in
/// an inner spawned task so a panic comes back through the join
/// handle and is recorded as a failed send instead of leaving the
/// marker spinning; `task::background` additionally reports errors
/// and waits for this work on graceful shutdown.
async fn deliver_order_screenshot(
    order_pk: i64,
    order_code: String,
    bot_token: String,
    group_chat_id: String,
    parts: OrderMessageParts,
    screenshot: (Vec<u8>, String, String),
) -> laravel::Result<()> {
    let handle = laravel::task::spawn(async move {
        telegram::send_order_to_group(&bot_token, &group_chat_id, &parts, screenshot).await
    });
    let outcome = match handle.await {
        Ok(Ok(telegram::PhotoSendOutcome::Sent(file_id))) => Ok(file_id),
        Ok(Ok(telegram::PhotoSendOutcome::Failed(reason))) => Err(reason),
        Ok(Err(error)) => Err(error.to_string()),
        Err(join_error) => Err(format!("group send task failed: {join_error}")),
    };
    resolve_group_send(order_pk, &order_code, outcome).await;
    Ok(())
}

/// Resolve the 'sending' marker: success stores the Telegram file_id
/// and marks 'sent'; failure records the reason in `group_send_error`
/// (Workstream K — never silent) and marks 'failed'.
async fn resolve_group_send(order_pk: i64, order_code: &str, outcome: Result<String, String>) {
    let stored = match Order::find(order_pk).await {
        Ok(Some(stored)) => stored,
        Ok(None) => {
            tracing::warn!(
                order_id = %order_code,
                "order row gone before its group send resolved"
            );
            return;
        }
        Err(error) => {
            tracing::error!(
                order_id = %order_code,
                %error,
                "could not load order to resolve its group-send marker"
            );
            return;
        }
    };
    let mut stored = stored;
    let updated = match outcome {
        Ok(file_id) => {
            laravel::model::update!(stored {
                screenshot_telegram_file_id: file_id,
                group_send_error: None::<String>,
                group_send_state: Order::GROUP_SEND_SENT.to_string(),
            })
            .await
        }
        Err(reason) => {
            tracing::error!(
                order_id = %order_code,
                error = %reason,
                "order group send failed — screenshot not delivered to Telegram group"
            );
            laravel::model::update!(stored {
                group_send_error: Some(reason),
                group_send_state: Order::GROUP_SEND_FAILED.to_string(),
            })
            .await
        }
    };
    if let Err(error) = updated {
        tracing::error!(
            order_id = %order_code,
            %error,
            "could not resolve the group-send marker; it stays on 'sending'"
        );
    }
}

/// Source `order_success`.
pub async fn success(user: Authenticated<User>, Params(order_id): Params<String>) -> laravel::Result<Page> {
    let order = Order::query()
        .filter(Order::order_id.eq(order_id.clone()))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    // Audit S-F5: owner-or-admin only, like the screenshot proxy —
    // another user's order id is a 404, not a peek at their order.
    if order.user_id != Some(user.id as i64) && !user.is_admin {
        return Err(laravel::abort(404));
    }
    let coin = Coin::find(order.coin_id).await?;
    Ok(inertia::render(
        "Coins/Success",
        props! {
            order => json!({
                "order_id": order.order_id,
                "coin_name": coin.map(|c| c.name).unwrap_or_default(),
                "coin_amount": order.coin_amount.clone().normalized().to_string(),
                "total_amount": order.total_amount.to_string(),
                "status": order.status,
                "created_at": telegram::fmt_timestamp(&order.created_at, "%b %d, %Y %H:%M"),
            }),
        },
    ))
}

/// Source `mask_username`: first + stars + last.
pub fn mask_username(username: &str) -> String {
    let chars: Vec<char> = username.chars().collect();
    match chars.len() {
        0 => String::new(),
        1 => username.to_string(),
        2 => format!("{}*", chars[0]),
        n => format!("{}{}{}", chars[0], "*".repeat(n - 2), chars[n - 1]),
    }
}

/// Source `mask_number`: all but the last 3 chars become stars.
pub fn mask_number(number: &str) -> String {
    let chars: Vec<char> = number.chars().collect();
    if chars.len() <= 3 {
        return "*".repeat(chars.len());
    }
    format!(
        "{}{}",
        "*".repeat(chars.len() - 3),
        chars[chars.len() - 3..].iter().collect::<String>()
    )
}

#[laravel::query]
pub struct SearchQuery {
    pub order_id: Option<String>,
}

/// Source `search_order` (masked display).
pub async fn search(_user: Authenticated<User>, Query(query): Query<SearchQuery>) -> laravel::Result<Page> {
    let raw = query.order_id.clone().unwrap_or_default();
    let cleaned = raw.trim().trim_start_matches('#').to_string();

    let mut order_view: Option<serde_json::Value> = None;
    let mut error: Option<String> = None;

    if !cleaned.is_empty() {
        let found = Order::query()
            .filter(Order::order_id.eq(cleaned.to_uppercase()))
            .first()
            .await?;
        match found {
            Some(order) => {
                let coin = Coin::find(order.coin_id).await?;
                let display_name = match order.user_id {
                    Some(uid) => {
                        let profile = TelegramProfile::query()
                            .filter(TelegramProfile::user_id.eq(uid))
                            .first()
                            .await?;
                        profile
                            .map(|p| p.display_name())
                            .unwrap_or_else(|| order.telegram_username.clone())
                    }
                    None => order.telegram_username.clone(),
                };
                let payments = OrderPayment::query()
                    .filter(OrderPayment::order_id.eq(order.id))
                    .get()
                    .await?;
                let globals = GlobalPaymentMethod::query().get().await?;
                let masked_payments: Vec<serde_json::Value> = payments
                    .iter()
                    .map(|p| {
                        json!({
                            "method_name": globals
                                .iter()
                                .find(|g| g.id == p.payment_method_id)
                                .map(|g| g.name.clone())
                                .unwrap_or_default(),
                            "user_number": mask_number(&p.user_number),
                        })
                    })
                    .collect();
                order_view = Some(json!({
                    "order_id": order.order_id,
                    "coin_name": coin.as_ref().map(|c| c.name.clone()).unwrap_or_default(),
                    "coin_amount": order.coin_amount.clone().normalized().to_string(),
                    "total_amount": order.total_amount.to_string(),
                    "status": order.status,
                    "created_at": telegram::fmt_timestamp(&order.created_at, "%b %d, %Y %H:%M"),
                    "has_sender_token": !order.sender_token.is_empty(),
                    "sender_token_label": coin
                        .as_ref()
                        .map(|c| c.sender_token_label.clone())
                        .filter(|label| !label.is_empty())
                        .unwrap_or_else(|| "Token".to_string()),
                    "masked_username": mask_username(display_name.trim_start_matches('@')),
                    "masked_payments": masked_payments,
                }));
            }
            None => {
                error = Some(format!("No order found with ID \"{cleaned}\"."));
            }
        }
    }

    Ok(inertia::render(
        "Coins/Search",
        props! { order => order_view, error, query => cleaned },
    ))
}

/// Source `_get_bot_token_for_order`: a token embedded in a stored
/// screenshot_url wins over the configured bot token.
fn bot_token_for_order(order: &Order, configured: &str) -> String {
    if !order.screenshot_url.is_empty()
        && let Some(start) = order.screenshot_url.find("/bot")
        && let Some(end) = order.screenshot_url[start + 4..].find('/')
    {
        return order.screenshot_url[start + 4..start + 4 + end].to_string();
    }
    configured.to_string()
}

/// Source `screenshot_proxy`. The framework has no staff flag yet, so —
/// like the source's non-staff branch — users only see their own orders
/// (staff access arrives with the admin wave).
pub async fn screenshot_proxy(
    user: Authenticated<User>,
    telegram_config: Section<Telegram>,
    Params(order_id): Params<String>,
) -> laravel::Result<Response> {
    let order = Order::query()
        .filter(Order::order_id.eq(order_id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    // Own orders only — plus admins, who review screenshots in the panel.
    if order.user_id != Some(user.id as i64) && !user.is_admin {
        return Err(laravel::abort(404));
    }
    if order.screenshot_telegram_file_id.is_empty() {
        return Err(laravel::abort(404));
    }
    let bot_token = bot_token_for_order(&order, telegram_config.bot_token());
    // Audit P-M1: screenshots are private — cache privately for an
    // hour (the public coin/broadcast proxies use `public`). The
    // bytes stream through; the resolved file path is cached
    // server-side so repeat views skip the getFile round-trip.
    telegram::proxy_file(&bot_token, &order.screenshot_telegram_file_id, "private, max-age=3600")
        .await?
        .ok_or_else(|| laravel::abort(404))
}

/// Coin photo proxy (user order 2026-12-09): coin photos live on
/// Telegram (the bot posted them to Group 1; only the `file_id` is
/// stored), so the bytes are streamed through the server — the bot
/// token and the `api.telegram.org/file/bot…` URL are never exposed to
/// the browser. Public like the source's thumbnail proxy (img tags).
/// Legacy local uploads never reach this route (their `image_url`
/// points at `/storage/…` directly).
pub async fn coin_photo_proxy(
    telegram_config: Section<Telegram>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let coin = Coin::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let Some(file_id) = coin.image_file_id.as_deref().filter(|f| !f.is_empty()) else {
        return Err(laravel::abort(404));
    };
    let bot_token = telegram_config.bot_token();
    if bot_token.is_empty() {
        return Err(laravel::abort(404));
    }
    telegram::proxy_file(bot_token, file_id, "public, max-age=3600")
        .await?
        .ok_or_else(|| laravel::abort(404))
}

/// Broadcast photo proxy (workstream J): same token-safe pattern as the
/// coin photo proxy — resolves the broadcast's stored Telegram file_id
/// and streams the bytes; the bot token never reaches the browser.
pub async fn broadcast_photo_proxy(
    telegram_config: Section<Telegram>,
    Params(id): Params<i64>,
) -> laravel::Result<Response> {
    let broadcast = crate::models::Broadcast::find(id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let Some(file_id) = broadcast.photo_file_id.as_deref().filter(|f| !f.is_empty()) else {
        return Err(laravel::abort(404));
    };
    let bot_token = telegram_config.bot_token();
    if bot_token.is_empty() {
        return Err(laravel::abort(404));
    }
    telegram::proxy_file(bot_token, file_id, "public, max-age=3600")
        .await?
        .ok_or_else(|| laravel::abort(404))
}

/// Source `telegram_webhook` (CSRF-exempt): secret-header verify, /start on
/// any message, approve/reject callbacks.
pub async fn webhook(telegram_config: Section<Telegram>, request: Request) -> laravel::Result<Response> {
    if request.method() != laravel::http::Method::POST {
        return Ok(json_response(405, json!({ "ok": false })));
    }

    // Audit S-F1: fail closed — a configured bot with NO webhook
    // secret must not process unauthenticated updates at all (the
    // check used to be skipped entirely when the secret was unset).
    if !telegram_config.bot_token().is_empty()
        && telegram_config
            .webhook_secret
            .as_deref()
            .filter(|s| !s.is_empty())
            .is_none()
    {
        tracing::error!("telegram webhook rejected: bot token is configured but TELEGRAM_WEBHOOK_SECRET is not set");
        return Ok(json_response(403, json!({ "ok": false })));
    }

    if let Some(expected) = telegram_config.webhook_secret.as_deref().filter(|s| !s.is_empty()) {
        let header = request.header("x-telegram-bot-api-secret-token").unwrap_or("");
        if header != expected {
            return Ok(json_response(403, json!({ "ok": false })));
        }
    }

    let Some(raw) = request.content() else {
        return Ok(json_response(400, json!({ "ok": false })));
    };
    let Ok(data) = serde_json::from_slice::<serde_json::Value>(raw) else {
        return Ok(json_response(400, json!({ "ok": false })));
    };

    // Audit B-M13: Telegram delivers at-least-once — claim the
    // update_id before any side effect so a redelivery of a
    // completed update runs nothing twice. Updates without an
    // update_id (never sent by Telegram itself) process as before.
    let update_id = data["update_id"].as_i64();
    if let Some(update_id) = update_id {
        match telegram::claim_telegram_update(update_id).await? {
            telegram::UpdateClaim::Claimed => {}
            telegram::UpdateClaim::Duplicate => {
                return Ok(json_response(200, json!({ "ok": true })));
            }
            telegram::UpdateClaim::InFlight => {
                // Another request owns this update; a non-200 makes
                // Telegram redeliver once that owner settles.
                return Ok(json_response(503, json!({ "ok": false })));
            }
        }
    }

    let result = process_webhook_update(&telegram_config, &data).await;
    if let Some(update_id) = update_id {
        match &result {
            Ok(_) => {
                if let Err(error) = telegram::complete_telegram_update(update_id).await {
                    tracing::error!(%error, update_id, "failed to stamp webhook update completed");
                }
            }
            Err(_) => {
                // Release the claim so the redelivery retries the
                // update instead of being deduped away.
                if let Err(error) = telegram::release_telegram_update(update_id).await {
                    tracing::error!(%error, update_id, "failed to release webhook update claim");
                }
            }
        }
    }
    result
}

async fn process_webhook_update(
    telegram_config: &Section<Telegram>,
    data: &serde_json::Value,
) -> laravel::Result<Response> {
    let bot_token = telegram_config.bot_token();

    // Live-only bot admin commands (/admin, /broadcast, /logout) are
    // handled first; any other message → /start message (source behaviour).
    if let Some(message) = data.get("message") {
        if !crate::http::handlers::bot_admin::handle_message(bot_token, message).await?
            && let Some(chat_id) = message["chat"]["id"].as_i64()
        {
            // User-ordered deviation: /start also registers the sender's
            // profile (broadcast audience). Best-effort — a failed upsert
            // must never break the start-message reply.
            if let Err(error) = telegram::register_bot_start(message).await {
                tracing::warn!(%error, "bot /start profile registration failed");
            }
            telegram::send_start_message(bot_token, chat_id).await?;
        }
        return Ok(json_response(200, json!({ "ok": true })));
    }

    let Some(callback) = data.get("callback_query") else {
        return Ok(json_response(200, json!({ "ok": true })));
    };

    // Broadcast confirm/cancel callbacks (live-only feature).
    if crate::http::handlers::bot_admin::handle_callback(bot_token, callback).await? {
        return Ok(json_response(200, json!({ "ok": true })));
    }

    let callback_id = callback["id"].as_str().unwrap_or_default();
    let chat_id = callback["message"]["chat"]["id"].as_i64().unwrap_or_default();
    let message_id = callback["message"]["message_id"].as_i64().unwrap_or_default();
    let cb_data = callback["data"].as_str().unwrap_or_default();

    let Some((action, order_id)) = cb_data.split_once(':') else {
        telegram::answer_callback(bot_token, callback_id, "Unknown action.").await?;
        return Ok(json_response(200, json!({ "ok": true })));
    };
    if action != "approve" && action != "reject" {
        telegram::answer_callback(bot_token, callback_id, "Unknown action.").await?;
        return Ok(json_response(200, json!({ "ok": true })));
    }

    // Audit S-F3/B-H3: order callbacks are only honoured from the
    // configured admin group chat — a button pressed anywhere else
    // (forwarded message, another chat) settles nothing.
    let configured_group = telegram_config.group_chat_id.as_deref().unwrap_or_default();
    if configured_group.is_empty() || chat_id.to_string() != configured_group {
        tracing::warn!(chat_id, "order callback ignored: chat is not the configured group chat");
        return Ok(json_response(200, json!({ "ok": true })));
    }

    let Some(mut order) = Order::query()
        .filter(Order::order_id.eq(order_id.to_string()))
        .first()
        .await?
    else {
        telegram::answer_callback(bot_token, callback_id, "Order not found.").await?;
        return Ok(json_response(200, json!({ "ok": true })));
    };

    // Audit S-F3/B-H2: only a PENDING order may transition — a stale
    // keyboard or redelivery acting on an approved/cancelled order is
    // a no-op (answer the callback, edit nothing, send no seller DM).
    if order.status != Order::STATUS_PENDING {
        telegram::answer_callback(bot_token, callback_id, "Order already handled.").await?;
        return Ok(json_response(200, json!({ "ok": true })));
    }

    let (new_status, active, answer) = if action == "approve" {
        (Order::STATUS_APPROVED, "approved", "Order approved!")
    } else {
        (Order::STATUS_CANCELLED, "rejected", "Order rejected.")
    };
    laravel::model::update!(order {
        status: new_status.to_string(),
    })
    .await?;
    telegram::answer_callback(bot_token, callback_id, answer).await?;

    // Rebuild caption + keyboard and notify the seller (source reloads the
    // order with coin + profile first).
    let coin = Coin::find(order.coin_id).await?;
    let payments = OrderPayment::query()
        .filter(OrderPayment::order_id.eq(order.id))
        .get()
        .await?;
    let globals = GlobalPaymentMethod::query().get().await?;
    let profile = match order.user_id {
        Some(uid) => {
            TelegramProfile::query()
                .filter(TelegramProfile::user_id.eq(uid))
                .first()
                .await?
        }
        None => None,
    };
    let (coin_name, sender_token_label) = match &coin {
        Some(coin) => (coin.name.clone(), coin.sender_token_label.clone()),
        None => (String::new(), String::new()),
    };
    let parts = OrderMessageParts {
        order_id: order.order_id.clone(),
        telegram_username: order.telegram_username.clone(),
        user_telegram_id: profile.as_ref().map(|p| p.telegram_id),
        coin_name,
        sender_token: order.sender_token.clone(),
        sender_token_label,
        coin_amount: order.coin_amount.clone(),
        total_amount: order.total_amount.to_string(),
        status: order.status.clone(),
        created_at: order.created_at,
        payments: payments
            .iter()
            .map(|p| {
                (
                    globals
                        .iter()
                        .find(|g| g.id == p.payment_method_id)
                        .map(|g| g.name.clone())
                        .unwrap_or_default(),
                    p.user_number.clone(),
                )
            })
            .collect(),
    };

    telegram::edit_message_caption(
        bot_token,
        chat_id,
        message_id,
        &telegram::build_order_message(&parts),
        telegram::build_keyboard(&order.order_id, Some(active)),
    )
    .await?;
    telegram::send_order_status_notification(bot_token, profile.as_ref().map(|p| p.telegram_id), &parts).await?;

    Ok(json_response(200, json!({ "ok": true })))
}
