use laravel::http::client::{self, Attachment, Request};
use laravel::model::create;
use laravel::testing::prelude::*;

use app::http::handlers::coins::{mask_number, mask_username};
use app::models::{Coin, Order, PriceTier, TelegramProfile, User};

async fn make_user(app: &Application) -> User {
    let _ = app;
    let user = create!(User {
        name: "Buyer",
        email: "buyer@telegram.local",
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
        username: "buyer",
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
    assert_eq!(mask_username("buyer"), "b***r");
    assert_eq!(mask_username("ab"), "a*");
    assert_eq!(mask_username("a"), "a");
    assert_eq!(mask_number("01712345678"), "********678");
    assert_eq!(mask_number("123"), "***");
}

// ── Workstream K: order screenshot group-send outcomes are recorded ───

fn app_with_telegram() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .with_env("TELEGRAM_GROUP_CHAT_ID", "-1001234567890")
        .create()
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
            ("telegram_username", "@buyer"),
            ("coin_amount", "5"),
            ("total_amount", "250.00"),
        ])
        .attach("screenshot", Attachment::fake_image("shot.png", 96, 96))
        .await
        .assert_redirect();

    // The order exists (money flow never breaks) but the failure is
    // visible: no file_id, and the Telegram error is stored on the row.
    let order = Order::query().first().await.expect("query").expect("order");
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
async fn order_screenshot_group_success_saves_file_id(app: Application) {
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

    app.post(format!("/coins/{}/order/submit/", coin.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .form([
            ("telegram_username", "@buyer"),
            ("coin_amount", "5"),
            ("total_amount", "250.00"),
        ])
        .attach("screenshot", Attachment::fake_image("shot.png", 96, 96))
        .await
        .assert_redirect();

    let order = Order::query().first().await.expect("query").expect("order");
    assert_eq!(order.screenshot_telegram_file_id, "ORDER_SHOT_ID");
    assert!(order.group_send_error.is_none());
}
