use laravel::http::client::{self, Attachment, Request};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

use app::http::handlers::coins::{mask_number, mask_username};
use app::models::{Coin, Order, PriceTier, TelegramProfile, User};

async fn make_user(app: &Application) -> User {
    let _ = app;
    let user = create!(User {
        name: "Seller",
        email: "seller@telegram.local",
        password: "password-password",
    })
    .await
    .expect("user");
    // A production session always has a linked Telegram profile (the
    // account was created by a Telegram login); the gate treats
    // profile-less sessions as "no Telegram" (see gate_matrix.rs).
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 777001,
        username: "seller",
    })
    .await
    .expect("profile");
    user
}

async fn make_coin_with_tier() -> (Coin, PriceTier) {
    let coin = create!(Coin {
        name: "PopCoin",
        description: "test coin",
        is_active: true,
        order: 1,
    })
    .await
    .expect("coin");
    let tier = create!(PriceTier {
        coin_id: coin.id,
        min_amount: laravel::numeric::Decimal::from(1000),
        max_amount: laravel::numeric::Decimal::from(10000),
        price_per_k: "50.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
    })
    .await
    .expect("tier");
    (coin, tier)
}

#[laravel::test]
async fn guests_are_redirected_from_coins(app: Application) {
    app.get("/coins/").await.assert_redirect_to("/require-telegram");
}

#[laravel::test]
async fn coins_home_renders_for_users(app: Application) {
    let user = make_user(&app).await;
    make_coin_with_tier().await;
    app.get("/coins/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok();
}

#[laravel::test]
async fn hidden_coin_is_excluded_from_public_surfaces(app: Application) {
    // User order 2026-12-09: a hidden coin behaves exactly like an
    // inactive one in public — absent from the home list, its detail
    // page 404s and price calculation finds no coin.
    let user = make_user(&app).await;
    let (visible, _tier) = make_coin_with_tier().await;
    let hidden = create!(Coin {
        name: "HiddenCoin",
        description: "test coin",
        is_active: true,
        order: 0,
        is_hidden: true,
    })
    .await
    .expect("hidden coin");
    create!(PriceTier {
        coin_id: hidden.id,
        min_amount: laravel::numeric::Decimal::from(1000),
        max_amount: laravel::numeric::Decimal::from(10000),
        price_per_k: "50.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
    })
    .await
    .expect("hidden tier");

    // Home list: only the visible coin, even though the hidden one
    // sorts first by display order.
    app.get("/coins/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_inertia()
        .component("Coins/Home")
        .equals("coins.0.name", "PopCoin")
        .missing("coins.1");

    // Detail for the hidden coin 404s, like an inactive coin.
    app.get(format!("/coins/{}/", hidden.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_not_found();

    // Price calculation finds no coin for the hidden one.
    app.get(format!("/coins/api/calculate/?coin_id={}&amount=5000", hidden.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "No Coin matches the given query." }));

    // The visible coin is unaffected.
    app.get(format!("/coins/{}/", visible.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok();
}

#[laravel::test]
async fn calculate_price_uses_the_matching_tier(app: Application) {
    let user = make_user(&app).await;
    let (coin, _tier) = make_coin_with_tier().await;
    app.get(format!("/coins/api/calculate/?coin_id={}&amount=5000", coin.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok()
        .assert_json(json!({ "total": 250.0, "price_per_k": 50.0, "tier_label": "1K – 10K" }));
}

#[laravel::test]
async fn calculate_price_rejects_out_of_range_amounts(app: Application) {
    let user = make_user(&app).await;
    let (coin, _tier) = make_coin_with_tier().await;
    app.get(format!("/coins/api/calculate/?coin_id={}&amount=99999", coin.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "Amount out of range" }));
}

#[laravel::test]
async fn calculate_price_is_exact_at_six_decimal_places(app: Application) {
    // K-based tiers with 6dp precision (user order 2026-12-09): the
    // tier spans 1.000001K – 2.123456K (stored raw as Decimal
    // 1000.001 – 2123.456) at 0.000001 per K. 2000 raw coins = 2K, so
    // the exact total is 2 × 0.000001 = 0.000002 — no f64 drift.
    let user = make_user(&app).await;
    let coin = create!(Coin {
        name: "PreciseCoin",
        description: "6dp coin",
        is_active: true,
        order: 2,
    })
    .await
    .expect("coin");
    create!(PriceTier {
        coin_id: coin.id,
        min_amount: "1000.001".parse::<laravel::numeric::Decimal>().expect("decimal"),
        max_amount: "2123.456".parse::<laravel::numeric::Decimal>().expect("decimal"),
        price_per_k: "0.000001".parse::<laravel::numeric::Decimal>().expect("decimal"),
    })
    .await
    .expect("tier");

    app.get(format!("/coins/api/calculate/?coin_id={}&amount=2000", coin.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok()
        .assert_json(json!({ "total": 0.000002, "price_per_k": 0.000001, "tier_label": "1.000001K – 2.123456K" }));
}

#[laravel::test]
async fn webhook_rejects_invalid_json(app: Application) {
    // Sent as text/plain: with an application/json content type the
    // framework itself rejects the malformed body (400) before the
    // handler runs; the handler's own bad-JSON contract is what the
    // source defines and what is asserted here.
    app.post("/coins/telegram/webhook/")
        .header("content-type", "text/plain")
        .body("not json")
        .await
        .assert_status(400)
        .assert_json(json!({ "ok": false }));
}

#[laravel::test]
async fn webhook_answers_messages_and_unknown_callbacks(app: Application) {
    app.post("/coins/telegram/webhook/")
        .json(json!({ "message": { "text": "/start", "chat": { "id": 42 } } }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));

    app.post("/coins/telegram/webhook/")
        .json(json!({
            "callback_query": {
                "id": "cb1",
                "data": "approve:MIH-MISSING1",
                "message": { "chat": { "id": 42 }, "message_id": 7 },
            },
        }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));
}

#[laravel::test]
async fn webhook_is_post_only(app: Application) {
    app.get("/coins/telegram/webhook/").await.assert_status(405);
}

#[test]
fn masking_matches_source() {
    assert_eq!(mask_username("seller"), "s****r");
    assert_eq!(mask_username("ab"), "a*");
    assert_eq!(mask_username("a"), "a");
    assert_eq!(mask_number("01712345678"), "********678");
    assert_eq!(mask_number("123"), "***");
}

// ── Decision D1: order screenshot group send is respond-first ───────
// (Workstream K awaited the send inline; the user approved reversing
// that on 2026-12-11 with a visible 'sending' marker. These tests
// assert the new contract with equal-or-stronger checks: the submit
// returns before a delayed Telegram send completes, and the marker
// resolves to 'sent'/'failed' with the same recorded outcomes.)

fn app_with_telegram() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .with_env("TELEGRAM_GROUP_CHAT_ID", "-1001234567890")
        .create()
}

/// Poll until the background group send resolves the marker.
async fn wait_for_group_send() -> Order {
    for _ in 0..200 {
        let order = Order::query().first().await.expect("query").expect("order");
        if order.group_send_state != Order::GROUP_SEND_SENDING && !order.group_send_state.is_empty() {
            return order;
        }
        laravel::task::sleep(50.milliseconds()).await;
    }
    panic!("group send marker never resolved");
}

#[laravel::test(app = app_with_telegram)]
async fn order_screenshot_group_failure_is_recorded_not_silent(app: Application) {
    let _http = client::fake().with("api.telegram.org/*", |_request: &Request| {
        client::response().status(403).json(json!({
            "ok": false, "error_code": 403,
            "description": "Forbidden: bot is not a member of the group chat",
        }))
    });
    let user = make_user(&app).await;
    let (coin, _tier) = make_coin_with_tier().await;

    app.post(format!("/coins/{}/order/submit/", coin.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .form([
            ("telegram_username", "@seller"),
            ("coin_amount", "5"),
            ("total_amount", "250.00"),
        ])
        .attach("screenshot", Attachment::fake_image("shot.png", 96, 96))
        .await
        .assert_redirect();

    // The order exists (money flow never breaks) and the background
    // failure is visible: marker resolved to 'failed', no file_id,
    // and the Telegram error is stored on the row.
    let order = wait_for_group_send().await;
    assert_eq!(order.group_send_state, Order::GROUP_SEND_FAILED);
    assert!(order.group_send_started_at.is_some());
    assert_eq!(order.screenshot_telegram_file_id, "");
    assert!(
        order
            .group_send_error
            .as_deref()
            .unwrap_or_default()
            .contains("not a member"),
        "group_send_error was: {:?}",
        order.group_send_error
    );
    assert!(order.screenshot_hash.is_some());
}

#[laravel::test(app = app_with_telegram)]
async fn order_submit_responds_before_group_send_completes(app: Application) {
    // The fake Telegram endpoint blocks for 3 s. Under the old inline
    // design the submit POST would take those 3 s; respond-first
    // returns immediately and the marker resolves afterwards.
    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        if request.url().contains("sendPhoto") {
            std::thread::sleep(std::time::Duration::from_secs(3));
            client::response().json(json!({
                "ok": true,
                "result": { "message_id": 9, "photo": [
                    { "file_id": "ORDER_SHOT_ID", "width": 800, "height": 800 }
                ] }
            }))
        } else {
            client::response().json(json!({ "ok": true, "result": {} }))
        }
    });
    let user = make_user(&app).await;
    let (coin, _tier) = make_coin_with_tier().await;

    let started = std::time::Instant::now();
    app.post(format!("/coins/{}/order/submit/", coin.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .form([
            ("telegram_username", "@seller"),
            ("coin_amount", "5"),
            ("total_amount", "250.00"),
        ])
        .attach("screenshot", Attachment::fake_image("shot.png", 96, 96))
        .await
        .assert_redirect();
    assert!(
        started.elapsed() < std::time::Duration::from_millis(1500),
        "submit waited for the Telegram send: {:?}",
        started.elapsed()
    );

    // Background completion stores the file_id and clears the marker
    // to 'sent' with no recorded error.
    let order = wait_for_group_send().await;
    assert_eq!(order.group_send_state, Order::GROUP_SEND_SENT);
    assert!(order.group_send_started_at.is_some());
    assert_eq!(order.screenshot_telegram_file_id, "ORDER_SHOT_ID");
    assert!(order.group_send_error.is_none());
}

// ── Audit fix wave 1 (2026-12-10) ────────────────────────────────────

fn dec(s: &str) -> laravel::numeric::Decimal {
    s.parse::<laravel::numeric::Decimal>().expect("decimal")
}

async fn submit_order_form(
    app: &Application,
    user: &User,
    coin_id: i64,
    amount_k: &str,
    total: &str,
) -> laravel::testing::TestResponse {
    app.post(format!("/coins/{coin_id}/order/submit/"))
        .acting_as(user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .form([
            ("telegram_username", "@seller"),
            ("coin_amount", amount_k),
            ("total_amount", total),
        ])
        .await
}

#[laravel::test]
async fn submit_amount_2675k_is_stored_and_priced_exactly(app: Application) {
    // B-H1: 2.675K through f64 stored 2674 raw. Exact Decimal:
    // 2.675 × 1000 = 2675 raw, priced 2.675 × ৳50 = ৳133.75.
    let user = make_user(&app).await;
    let (coin, _tier) = make_coin_with_tier().await;

    submit_order_form(&app, &user, coin.id, "2.675", "133.75")
        .await
        .assert_redirect();

    let order = Order::query().first().await.expect("query").expect("order");
    assert_eq!(order.coin_amount, dec("2675"));
    assert_eq!(order.total_amount, dec("133.75"));
}

#[laravel::test]
async fn submit_at_exact_fractional_tier_start_succeeds(app: Application) {
    // B-H1: a tier starting at 1.000001K (1000.001 raw) at ৳10 per K.
    // Buying exactly the start: raw 1000.001, total 1.000001 × 10 =
    // ৳10.00001 — previously degraded to 1000 raw and rejected as
    // outside the allowed range.
    let user = make_user(&app).await;
    let coin = create!(Coin {
        name: "PreciseCoin",
        description: "6dp coin",
        is_active: true,
        order: 2,
    })
    .await
    .expect("coin");
    create!(PriceTier {
        coin_id: coin.id,
        min_amount: dec("1000.001"),
        max_amount: dec("2123.456"),
        price_per_k: dec("10"),
    })
    .await
    .expect("tier");

    submit_order_form(&app, &user, coin.id, "1.000001", "10.00001")
        .await
        .assert_redirect();

    let order = Order::query().first().await.expect("query").expect("order");
    assert_eq!(order.coin_amount, dec("1000.001"));
    assert_eq!(order.total_amount, dec("10.00001"));
}

fn app_with_token_no_secret() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .create()
}

#[laravel::test(app = app_with_token_no_secret)]
async fn webhook_fails_closed_when_secret_unset_but_bot_configured(app: Application) {
    // S-F1: with a bot token configured but TELEGRAM_WEBHOOK_SECRET
    // unset, forged updates are rejected and create nothing.
    app.post("/coins/telegram/webhook/")
        .json(json!({ "message": { "text": "/start", "chat": { "id": 42, "type": "private" }, "from": { "id": 42 } } }))
        .await
        .assert_status(403)
        .assert_json(json!({ "ok": false }));
    assert_eq!(TelegramProfile::query().count().await.expect("count"), 0);

    app.post("/coins/telegram/webhook/")
        .json(json!({
            "callback_query": {
                "id": "cb-forged",
                "data": "approve:MIH-ANYTHING",
                "from": { "id": 42 },
                "message": { "chat": { "id": 42 }, "message_id": 7 },
            },
        }))
        .await
        .assert_status(403);
    assert_eq!(Order::query().count().await.expect("count"), 0);
}

fn app_with_webhook_secret() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .with_env("TELEGRAM_WEBHOOK_SECRET", "test-secret")
        .with_env("TELEGRAM_GROUP_CHAT_ID", "-1001234567890")
        .create()
}

/// Telegram calls captured by the callback tests' fake, as
/// (method-url, payload) pairs.
static CALLBACK_SENT: std::sync::Mutex<Vec<(String, serde_json::Value)>> = std::sync::Mutex::new(Vec::new());

fn callback_calls(method: &str) -> usize {
    CALLBACK_SENT
        .lock()
        .expect("lock")
        .iter()
        .filter(|(url, _)| url.contains(method))
        .count()
}

async fn make_order_direct(coin_id: i64, order_id: &str, status: &str, user_id: Option<i64>) -> Order {
    create!(Order {
        order_id: order_id.to_string(),
        coin_id,
        telegram_username: "@seller".to_string(),
        user_id,
        coin_amount: dec("5000"),
        total_amount: dec("250.00"),
        status: status.to_string(),
    })
    .await
    .expect("order")
}

fn order_callback(order_id: &str, action: &str, chat_id: i64) -> serde_json::Value {
    json!({
        "callback_query": {
            "id": format!("cb-{order_id}-{action}-{chat_id}"),
            "data": format!("{action}:{order_id}"),
            "from": { "id": 4242 },
            "message": { "chat": { "id": chat_id }, "message_id": 7 },
        },
    })
}

#[laravel::test(app = app_with_webhook_secret)]
async fn webhook_order_callbacks_require_group_chat_and_pending_status(app: Application) {
    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        CALLBACK_SENT
            .lock()
            .expect("lock")
            .push((request.url().to_string(), request.data().clone()));
        client::response().json(json!({ "ok": true, "result": {} }))
    });
    let user = make_user(&app).await;
    let (coin, _tier) = make_coin_with_tier().await;
    let order = make_order_direct(coin.id, "MIH-CALLBK1", "pending", Some(user.id as i64)).await;
    let _ = order;

    // (a) Callback from a different chat: ignored entirely — order
    // stays pending and Telegram is not asked to edit or DM anything.
    app.post("/coins/telegram/webhook/")
        .header("x-telegram-bot-api-secret-token", "test-secret")
        .json(order_callback("MIH-CALLBK1", "approve", 42))
        .await
        .assert_ok();
    let stored = Order::query().first().await.expect("query").expect("order");
    assert_eq!(stored.status, "pending");
    assert_eq!(callback_calls("editMessageCaption"), 0);
    assert_eq!(callback_calls("sendMessage"), 0);

    // Normal path: pending approve from the configured group works.
    app.post("/coins/telegram/webhook/")
        .header("x-telegram-bot-api-secret-token", "test-secret")
        .json(order_callback("MIH-CALLBK1", "approve", -1001234567890))
        .await
        .assert_ok();
    let stored = Order::query().first().await.expect("query").expect("order");
    assert_eq!(stored.status, "approved");
    assert_eq!(callback_calls("editMessageCaption"), 1);
    let dms_after_approve = callback_calls("sendMessage");
    assert_eq!(dms_after_approve, 1);

    // (b) Reject on the now-approved order: no-op — status unchanged,
    // no further caption edit, no further seller DM.
    app.post("/coins/telegram/webhook/")
        .header("x-telegram-bot-api-secret-token", "test-secret")
        .json(order_callback("MIH-CALLBK1", "reject", -1001234567890))
        .await
        .assert_ok();
    let stored = Order::query().first().await.expect("query").expect("order");
    assert_eq!(stored.status, "approved");
    assert_eq!(callback_calls("editMessageCaption"), 1);
    assert_eq!(callback_calls("sendMessage"), dms_after_approve);
}

#[laravel::test]
async fn order_success_page_is_owner_only(app: Application) {
    // S-F5: another user's order id 404s; the owner gets the page.
    let owner = make_user(&app).await;
    let other = create!(User {
        name: "Other",
        email: "other@telegram.local",
        password: "password-password",
    })
    .await
    .expect("other user");
    create!(TelegramProfile {
        user_id: other.id as i64,
        telegram_id: 777002,
        username: "other",
    })
    .await
    .expect("other profile");
    let (coin, _tier) = make_coin_with_tier().await;
    make_order_direct(coin.id, "MIH-OWNED01", "pending", Some(owner.id as i64)).await;

    app.get("/coins/order/MIH-OWNED01/success/")
        .acting_as(&other)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_not_found();

    app.get("/coins/order/MIH-OWNED01/success/")
        .acting_as(&owner)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok();
}

#[laravel::test(app = app_with_telegram)]
async fn screenshot_proxy_sends_private_cache_header(app: Application) {
    // P-M1: the screenshot proxy gains `private, max-age=3600`.
    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        if request.url().contains("getFile") {
            client::response().json(json!({
                "ok": true,
                "result": { "file_path": "photos/shot_1.jpg" }
            }))
        } else {
            client::response()
                .header("content-type", "image/jpeg")
                .body("FAKE-JPEG-BYTES")
        }
    });
    let user = make_user(&app).await;
    let (coin, _tier) = make_coin_with_tier().await;
    let mut order = make_order_direct(coin.id, "MIH-SHOT001", "pending", Some(user.id as i64)).await;
    laravel::model::update!(order {
        screenshot_telegram_file_id: "SHOT_FILE_ID".to_string(),
    })
    .await
    .expect("store file id");
    let _ = order;

    app.get("/coins/order/MIH-SHOT001/screenshot/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok()
        .assert_header("cache-control", "private, max-age=3600");
}

#[test]
fn screenshot_hash_conflict_errors_are_recognised() {
    // B-H4a: both drivers name the column in the constraint error.
    assert!(app::http::handlers::coins::is_screenshot_hash_conflict(
        &laravel::Error::msg("UNIQUE constraint failed: orders.screenshot_hash")
    ));
    assert!(app::http::handlers::coins::is_screenshot_hash_conflict(
        &laravel::Error::msg("duplicate key value violates unique constraint \"orders_screenshot_hash_key\"")
    ));
    assert!(!app::http::handlers::coins::is_screenshot_hash_conflict(
        &laravel::Error::msg("UNIQUE constraint failed: orders.order_id")
    ));
}

#[laravel::test(app = app_with_telegram)]
async fn duplicate_screenshot_submit_is_friendly_and_creates_one_order(app: Application) {
    // B-H4a (pre-check surface): the same screenshot twice yields the
    // friendly duplicate outcome, never a second order or a 500.
    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        if request.url().contains("sendPhoto") {
            client::response().json(json!({
                "ok": true,
                "result": { "message_id": 9, "photo": [
                    { "file_id": "ORDER_SHOT_ID", "width": 800, "height": 800 }
                ] }
            }))
        } else {
            client::response().json(json!({ "ok": true, "result": {} }))
        }
    });
    let user = make_user(&app).await;
    let (coin, _tier) = make_coin_with_tier().await;

    for _ in 0..2 {
        app.post(format!("/coins/{}/order/submit/", coin.id))
            .acting_as(&user)
            .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
            .cookie("tg_web_check", "gate-token")
            .form([
                ("telegram_username", "@seller"),
                ("coin_amount", "5"),
                ("total_amount", "250.00"),
            ])
            .attach("screenshot", Attachment::fake_image("shot.png", 96, 96))
            .await
            .assert_redirect();
    }
    assert_eq!(Order::query().count().await.expect("count"), 1);
}
