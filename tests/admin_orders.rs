use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{Coin, Order, PriceTier, TelegramProfile, User};

async fn make_user(email: &str, is_admin: bool) -> User {
    create!(User {
        name: "Person",
        email: email.to_string(),
        password: "password-password",
        is_admin,
    })
    .await
    .expect("user")
}

async fn make_order(coin: &Coin, order_id: &str, status: &str) -> Order {
    create!(Order {
        order_id: order_id.to_string(),
        coin_id: coin.id,
        telegram_username: "@seller",
        coin_amount: "5000".parse::<laravel::numeric::Decimal>().expect("decimal"),
        total_amount: "250.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
        status: status.to_string(),
    })
    .await
    .expect("order")
}

/// App variant with the bot configured, so order-status DMs would
/// really be attempted (and counted by the HTTP fake).
fn app_with_telegram() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .create()
}

async fn make_coin() -> Coin {
    create!(Coin {
        name: "AdminCoin",
        description: "",
        is_active: true,
        order: 1,
    })
    .await
    .expect("coin")
}

#[laravel::test]
async fn dashboard_requires_admin(app: Application) {
    let plain = make_user("dash-plain@telegram.local", false).await;
    app.get("/admin/").acting_as(&plain).await.assert_forbidden();
    let admin = make_user("dash-admin@telegram.local", true).await;
    app.get("/admin/").acting_as(&admin).await.assert_ok();
}

#[laravel::test]
async fn quick_action_approves_and_validates(app: Application) {
    let _http = client::fake();
    let admin = make_user("qa-admin@telegram.local", true).await;
    let coin = make_coin().await;
    let order = make_order(&coin, "MIH-QA0001", "pending").await;
    let _ = order;

    // Unknown action -> source contract: 200 {ok:false}.
    app.post("/admin/coins/order/MIH-QA0001/quick-action/")
        .acting_as(&admin)
        .json(json!({ "action": "explode" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": false, "error": "Unknown action" }));

    // Missing order -> 404 {ok:false}.
    app.post("/admin/coins/order/MIH-NOPE/quick-action/")
        .acting_as(&admin)
        .json(json!({ "action": "approve" }))
        .await
        .assert_status(404)
        .assert_json(json!({ "ok": false, "error": "Order not found" }));

    app.post("/admin/coins/order/MIH-QA0001/quick-action/")
        .acting_as(&admin)
        .json(json!({ "action": "approve" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "new_status": "approved", "order_id": "MIH-QA0001" }));

    let after = Order::query().first().await.expect("query").expect("order");
    assert_eq!(after.status, "approved");
}

#[laravel::test]
async fn bulk_action_transitions_selected_orders(app: Application) {
    let _http = client::fake();
    let admin = make_user("bulk-admin@telegram.local", true).await;
    let coin = make_coin().await;
    let first = make_order(&coin, "MIH-BULK01", "pending").await;
    let second = make_order(&coin, "MIH-BULK02", "pending").await;

    app.post("/admin/orders/bulk/")
        .acting_as(&admin)
        .json(json!({ "action": "cancel", "order_ids": [first.id, second.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "updated": 2 }));

    let statuses: Vec<String> = Order::query()
        .order_by(Order::id.asc())
        .get()
        .await
        .expect("orders")
        .iter()
        .map(|o| o.status.clone())
        .collect();
    assert_eq!(statuses, vec!["cancelled".to_string(), "cancelled".to_string()]);
}

#[laravel::test]
async fn coin_crud_with_inlines_and_toggle(app: Application) {
    let admin = make_user("coin-admin@telegram.local", true).await;

    app.post("/admin/coins/new/")
        .acting_as(&admin)
        .form([
            ("name", "CrudCoin"),
            ("description", "desc"),
            ("is_active", "true"),
            ("order", "3"),
            ("require_sender_token", "false"),
            ("sender_token_label", "Coupon"),
            ("tiers_json", r#"[{"min_k":"1","max_k":"10","price_per_k":"50.00"}]"#),
            ("receivers_json", r#"[{"username":"@recv","note":"main"}]"#),
        ])
        .await
        .assert_redirect_to("/admin/coins/");

    let coin = Coin::query().first().await.expect("query").expect("coin");
    assert_eq!(coin.name, "CrudCoin");
    let tiers = PriceTier::query()
        .filter(PriceTier::coin_id.eq(coin.id))
        .get()
        .await
        .expect("tiers");
    assert_eq!(tiers.len(), 1);
    // Tiers are entered in K (user order 2026-12-09) and stored as raw
    // Decimal bounds: 1K–10K at 50.00 per K.
    let dec = |s: &str| s.parse::<laravel::numeric::Decimal>().expect("decimal");
    assert_eq!(tiers[0].min_amount, dec("1000"));
    assert_eq!(tiers[0].max_amount, dec("10000"));
    assert_eq!(tiers[0].price_per_k, dec("50"));

    // Toggle sender token flips the flag and reports the label.
    app.post(format!("/admin/coins/{}/toggle-sender-token/", coin.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "value": true, "label": "Coupon" }));

    // Delete removes the coin (and cascades like Django).
    app.post(format!("/admin/coins/{}/delete/", coin.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/coins/");
    assert_eq!(Coin::query().count().await.expect("count"), 0);
    assert_eq!(PriceTier::query().count().await.expect("count"), 0);
}

#[laravel::test]
async fn coins_list_props_carry_sender_token_state(app: Application) {
    // User order 2026-12-09: the Coins list Token toggle must show its
    // ON/OFF state unambiguously — the list props carry each coin's
    // require_sender_token flag (the button label is driven 1:1 by
    // it), and a toggle is reflected in the reloaded props at once.
    let admin = make_user("coins-props-admin@telegram.local", true).await;
    let off = create!(Coin {
        name: "OffCoin",
        description: "",
        is_active: true,
        order: 1,
        require_sender_token: false,
        sender_token_label: "Coupon",
    })
    .await
    .expect("off coin");
    let _on = create!(Coin {
        name: "OnCoin",
        description: "",
        is_active: true,
        order: 2,
        require_sender_token: true,
        sender_token_label: "Coupon",
    })
    .await
    .expect("on coin");

    app.get("/admin/coins/")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Coins")
        .equals("coins.0.require_sender_token", false)
        .equals("coins.1.require_sender_token", true);

    // Toggle the OFF coin on: the reloaded props show the new state.
    app.post(format!("/admin/coins/{}/toggle-sender-token/", off.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "value": true, "label": "Coupon" }));

    app.get("/admin/coins/")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Coins")
        .equals("coins.0.require_sender_token", true)
        .equals("coins.1.require_sender_token", true);
}

#[laravel::test]
async fn coin_hide_toggle_moves_coin_between_list_sections(app: Application) {
    // User order 2026-12-09: a Hide toggle on the Coins list, working
    // exactly like the Token toggle; hidden coins leave the main list
    // props and appear under `hidden_coins` until unhidden.
    let admin = make_user("coins-hide-admin@telegram.local", true).await;
    let coin = create!(Coin {
        name: "HideCoin",
        description: "",
        is_active: true,
        order: 1,
    })
    .await
    .expect("coin");
    let _other = create!(Coin {
        name: "StayCoin",
        description: "",
        is_active: true,
        order: 2,
    })
    .await
    .expect("other coin");
    assert!(!coin.is_hidden);

    // Visible at first: both coins are in the main `coins` props.
    app.get("/admin/coins/")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Coins")
        .has("hidden_coins")
        .equals("coins.0.name", "HideCoin")
        .equals("coins.0.is_hidden", false)
        .equals("coins.1.name", "StayCoin");

    // Hide it: the endpoint flips + persists, props move the coin.
    app.post(format!("/admin/coins/{}/toggle-hidden/", coin.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "value": true }));
    let stored = Coin::find(coin.id).await.expect("query").expect("coin");
    assert!(stored.is_hidden);

    app.get("/admin/coins/")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Coins")
        .equals("coins.0.name", "StayCoin")
        .missing("coins.1")
        .equals("hidden_coins.0.name", "HideCoin")
        .equals("hidden_coins.0.is_hidden", true);

    // Unhide restores it to the main list.
    app.post(format!("/admin/coins/{}/toggle-hidden/", coin.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "value": false }));
    let stored = Coin::find(coin.id).await.expect("query").expect("coin");
    assert!(!stored.is_hidden);

    app.get("/admin/coins/")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Coins")
        .equals("coins.0.name", "HideCoin")
        .equals("coins.1.name", "StayCoin")
        .missing("hidden_coins.0");

    // The toggle is admin-only, like every coin action.
    let plain = make_user("coins-hide-plain@telegram.local", false).await;
    app.post(format!("/admin/coins/{}/toggle-hidden/", coin.id))
        .acting_as(&plain)
        .await
        .assert_forbidden();
}

async fn stored_order(id: i64) -> i64 {
    Coin::find(id).await.expect("query").expect("coin").order
}

#[laravel::test]
async fn coin_reorder_merges_visible_order_around_hidden_coins(app: Application) {
    // User order 2026-12-09: reorder coins right on the list page.
    // The endpoint takes the visible coins in their new order and
    // merges them into the full list, so a hidden coin keeps its
    // exact slot while everything is renumbered 0..n-1.
    let admin = make_user("coins-reorder-admin@telegram.local", true).await;
    let first = create!(Coin {
        name: "FirstCoin",
        description: "",
        is_active: true,
        order: 0,
    })
    .await
    .expect("coin");
    let hidden = create!(Coin {
        name: "MiddleHidden",
        description: "",
        is_active: true,
        order: 1,
        is_hidden: true,
    })
    .await
    .expect("coin");
    let second = create!(Coin {
        name: "SecondCoin",
        description: "",
        is_active: true,
        order: 2,
    })
    .await
    .expect("coin");
    let third = create!(Coin {
        name: "ThirdCoin",
        description: "",
        is_active: true,
        order: 3,
    })
    .await
    .expect("coin");

    // Reverse the visible coins; the hidden coin sits at slot 1 and
    // must keep that slot while the visible slots (0, 2, 3) refill.
    app.post("/admin/coins/reorder/")
        .acting_as(&admin)
        .json(json!({ "coin_ids": [third.id, second.id, first.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));
    assert_eq!(stored_order(third.id).await, 0);
    assert_eq!(stored_order(hidden.id).await, 1);
    assert_eq!(stored_order(second.id).await, 2);
    assert_eq!(stored_order(first.id).await, 3);

    // The admin list props follow the new order.
    app.get("/admin/coins/")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Coins")
        .equals("coins.0.name", "ThirdCoin")
        .equals("coins.1.name", "SecondCoin")
        .equals("coins.2.name", "FirstCoin")
        .equals("hidden_coins.0.name", "MiddleHidden");

    // A stale payload (a visible coin missing) is refused and the
    // stored order does not move.
    app.post("/admin/coins/reorder/")
        .acting_as(&admin)
        .json(json!({ "coin_ids": [first.id, second.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": false, "error": "Coin list changed — reload and try again" }));
    assert_eq!(stored_order(third.id).await, 0);
    assert_eq!(stored_order(first.id).await, 3);

    // The endpoint is admin-only, like every coin action.
    let plain = make_user("coins-reorder-plain@telegram.local", false).await;
    app.post("/admin/coins/reorder/")
        .acting_as(&plain)
        .json(json!({ "coin_ids": [third.id, second.id, first.id] }))
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn coin_reorder_drives_the_public_home_order(app: Application) {
    // The public home list sorts by the same `order` column the
    // reorder endpoint rewrites, so a list-page reorder is exactly
    // what sellers see.
    let admin = make_user("coins-reorder-pub-admin@telegram.local", true).await;
    let viewer = make_user("coins-reorder-viewer@telegram.local", false).await;
    create!(TelegramProfile {
        user_id: viewer.id as i64,
        telegram_id: 777002,
        username: "viewer",
    })
    .await
    .expect("profile");
    let alpha = create!(Coin {
        name: "AlphaCoin",
        description: "",
        is_active: true,
        order: 0,
    })
    .await
    .expect("coin");
    let beta = create!(Coin {
        name: "BetaCoin",
        description: "",
        is_active: true,
        order: 1,
    })
    .await
    .expect("coin");
    for coin in [&alpha, &beta] {
        create!(PriceTier {
            coin_id: coin.id,
            min_amount: laravel::numeric::Decimal::from(1000),
            max_amount: laravel::numeric::Decimal::from(10000),
            price_per_k: "50.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
        })
        .await
        .expect("tier");
    }

    app.post("/admin/coins/reorder/")
        .acting_as(&admin)
        .json(json!({ "coin_ids": [beta.id, alpha.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));

    app.get("/coins/")
        .acting_as(&viewer)
        .with_session(json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_inertia()
        .component("Coins/Home")
        .equals("coins.0.name", "BetaCoin")
        .equals("coins.1.name", "AlphaCoin");
}

fn coin_form(tiers_json: &str) -> Vec<(&str, &str)> {
    vec![
        ("name", "TierCoin"),
        ("description", "desc"),
        ("is_active", "true"),
        ("order", "3"),
        ("require_sender_token", "false"),
        ("sender_token_label", ""),
        ("tiers_json", tiers_json),
        ("receivers_json", "[]"),
    ]
}

#[laravel::test]
async fn coin_tier_six_decimal_places_save_exactly(app: Application) {
    // User order 2026-12-09: tiers are entered in K with up to 6
    // decimal places; storage keeps exact raw Decimal bounds.
    let admin = make_user("tier6-admin@telegram.local", true).await;

    app.post("/admin/coins/new/")
        .acting_as(&admin)
        .form(coin_form(
            r#"[{"min_k":"1.000001","max_k":"2.123456","price_per_k":"0.000001"}]"#,
        ))
        .await
        .assert_redirect_to("/admin/coins/");

    let tiers = PriceTier::query().get().await.expect("tiers");
    assert_eq!(tiers.len(), 1);
    let dec = |s: &str| s.parse::<laravel::numeric::Decimal>().expect("decimal");
    assert_eq!(tiers[0].min_amount, dec("1000.001"));
    assert_eq!(tiers[0].max_amount, dec("2123.456"));
    assert_eq!(tiers[0].price_per_k, dec("0.000001"));
}

#[laravel::test]
async fn coin_tier_seven_decimal_places_are_rejected(app: Application) {
    // More than 6 decimal places is a hard error — money-like inputs
    // are never silently rounded.
    let admin = make_user("tier7-admin@telegram.local", true).await;

    app.post("/admin/coins/new/")
        .acting_as(&admin)
        .form(coin_form(r#"[{"min_k":"1.0000001","max_k":"2","price_per_k":"1"}]"#))
        .await
        .assert_redirect_to("/admin/coins/new/");
    assert_eq!(Coin::query().count().await.expect("count"), 0);
    assert_eq!(PriceTier::query().count().await.expect("count"), 0);
}

#[laravel::test]
async fn coin_tier_start_below_one_k_is_accepted(app: Application) {
    // User clarification 2026-12-09: the 1K minimum start is NOT
    // required — a tier may start below 1K; the values simply
    // calculate as K. 0.5K start is stored exactly as raw 500.
    let admin = make_user("tierlow-admin@telegram.local", true).await;

    app.post("/admin/coins/new/")
        .acting_as(&admin)
        .form(coin_form(r#"[{"min_k":"0.5","max_k":"2","price_per_k":"1"}]"#))
        .await
        .assert_redirect_to("/admin/coins/");

    let coin = Coin::query().first().await.expect("coin").expect("coin row");
    let tiers = PriceTier::query().get().await.expect("tiers");
    assert_eq!(tiers.len(), 1);
    let dec = |s: &str| s.parse::<laravel::numeric::Decimal>().expect("decimal");
    assert_eq!(tiers[0].min_amount, dec("500"));
    assert_eq!(tiers[0].max_amount, dec("2000"));
    assert_eq!(tiers[0].price_per_k, dec("1"));

    // Calculator: 500 raw coins = 0.5K at 1 per K — the exact total
    // is 0.5 × 1 = 0.5 (hand-computed Decimal expectation).
    let seller = make_user("tierlow-seller@telegram.local", false).await;
    create!(app::models::TelegramProfile {
        user_id: seller.id as i64,
        telegram_id: 777002,
        username: "tierlowseller",
    })
    .await
    .expect("profile");
    app.get(format!("/coins/api/calculate/?coin_id={}&amount=500", coin.id))
        .acting_as(&seller)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok()
        .assert_json(json!({ "total": 0.5, "price_per_k": 1.0, "tier_label": "0.5K – 2K" }));
}

#[laravel::test]
async fn orders_list_and_detail_render(app: Application) {
    let admin = make_user("list-admin@telegram.local", true).await;
    let coin = make_coin().await;
    make_order(&coin, "MIH-LIST01", "pending").await;
    app.get("/admin/orders/").acting_as(&admin).await.assert_ok();
    app.get("/admin/orders/?status=pending")
        .acting_as(&admin)
        .await
        .assert_ok();
    app.get("/admin/orders/MIH-LIST01/").acting_as(&admin).await.assert_ok();
    app.get("/admin/orders/MIH-MISSING/")
        .acting_as(&admin)
        .await
        .assert_not_found();
}

#[laravel::test(app = app_with_telegram)]
async fn quick_action_on_decided_order_changes_nothing_and_sends_no_dm(app: Application) {
    // Audit B-H2 (admin half): only PENDING orders may transition. A
    // quick action on an approved order must not flip it, must not
    // count as a transition, and must not DM the seller again.
    let http = client::fake().with("api.telegram.org/*", json!({ "ok": true, "result": {} }));
    let admin = make_user("qa2-admin@telegram.local", true).await;
    let seller = make_user("qa2-seller@telegram.local", false).await;
    create!(TelegramProfile {
        user_id: seller.id as i64,
        telegram_id: 606060,
        username: "decidedseller",
    })
    .await
    .expect("profile");
    let coin = make_coin().await;
    create!(Order {
        order_id: "MIH-DECIDED".to_string(),
        coin_id: coin.id,
        telegram_username: "@decidedseller".to_string(),
        user_id: Some(seller.id as i64),
        coin_amount: "5000".parse::<laravel::numeric::Decimal>().expect("decimal"),
        total_amount: "250.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
        status: "approved".to_string(),
    })
    .await
    .expect("order");

    for action in ["approve", "cancel"] {
        app.post("/admin/coins/order/MIH-DECIDED/quick-action/")
            .acting_as(&admin)
            .json(json!({ "action": action }))
            .await
            .assert_ok()
            .assert_json(json!({
                "ok": false,
                "error": "Order is not pending",
                "new_status": "approved",
                "order_id": "MIH-DECIDED",
            }));
    }
    http.assert_sent_count(0);
    let after = Order::query().first().await.expect("query").expect("order");
    assert_eq!(after.status, "approved");
}

#[laravel::test]
async fn bulk_action_counts_only_real_transitions(app: Application) {
    // Audit B-H2: bulk actions transition only the pending orders in
    // the selection; already-decided orders are untouched and the
    // reported count is the number actually transitioned.
    let _http = client::fake();
    let admin = make_user("bulk2-admin@telegram.local", true).await;
    let coin = make_coin().await;
    let pending = make_order(&coin, "MIH-MIX01", "pending").await;
    let approved = make_order(&coin, "MIH-MIX02", "approved").await;
    let cancelled = make_order(&coin, "MIH-MIX03", "cancelled").await;

    app.post("/admin/orders/bulk/")
        .acting_as(&admin)
        .json(json!({ "action": "cancel", "order_ids": [pending.id, approved.id, cancelled.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "updated": 1 }));

    let statuses: Vec<String> = Order::query()
        .order_by(Order::id.asc())
        .get()
        .await
        .expect("orders")
        .iter()
        .map(|o| o.status.clone())
        .collect();
    assert_eq!(
        statuses,
        vec!["cancelled".to_string(), "approved".to_string(), "cancelled".to_string()]
    );
}

#[laravel::test]
async fn orders_index_search_status_and_second_page(app: Application) {
    // Audit P-H1: search + status filter + pagination over more than
    // one page of orders, all resolved by the index endpoint.
    let admin = make_user("idx-admin@telegram.local", true).await;
    let coin = make_coin().await;
    for i in 1..=12 {
        create!(Order {
            order_id: format!("MIH-SEEK{i:02}"),
            coin_id: coin.id,
            telegram_username: "@seekme".to_string(),
            coin_amount: "5000".parse::<laravel::numeric::Decimal>().expect("decimal"),
            total_amount: "250.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
            status: "pending".to_string(),
        })
        .await
        .expect("order");
    }
    for i in 1..=3 {
        create!(Order {
            order_id: format!("MIH-SEEKX{i}"),
            coin_id: coin.id,
            telegram_username: "@seekme".to_string(),
            coin_amount: "5000".parse::<laravel::numeric::Decimal>().expect("decimal"),
            total_amount: "250.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
            status: "approved".to_string(),
        })
        .await
        .expect("order");
    }
    make_order(&coin, "MIH-OTHER1", "pending").await;

    app.get("/admin/orders/?q=seekme&status=pending&page=2")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Orders")
        .equals("total", 12)
        .equals("counts.all", 15)
        .equals("counts.pending", 12)
        .equals("counts.approved", 3)
        .equals("page", 2)
        .equals("pages", 2)
        .has_count("orders", 2);
}

#[laravel::test]
async fn order_payment_amount_keeps_six_decimal_places(_app: Application) {
    // Audit B-M7: per-payment amounts store at decimal(18,6) like the
    // order total (migration 000016) — a 6dp amount round-trips exact.
    let coin = make_coin().await;
    let order = make_order(&coin, "MIH-PAY6DP", "pending").await;
    let global = create!(app::models::GlobalPaymentMethod {
        name: "bKash6",
        description: "",
        is_active: true,
    })
    .await
    .expect("global");
    create!(app::models::OrderPayment {
        order_id: order.id,
        payment_method_id: global.id,
        user_number: "01700000000".to_string(),
        amount: "123.123456".parse::<laravel::numeric::Decimal>().expect("decimal"),
        is_global: true,
    })
    .await
    .expect("payment");

    let stored = app::models::OrderPayment::query()
        .first()
        .await
        .expect("query")
        .expect("payment");
    assert_eq!(
        stored.amount,
        "123.123456".parse::<laravel::numeric::Decimal>().expect("decimal")
    );
}

#[laravel::test]
async fn malformed_coin_json_payloads_keep_existing_children(app: Application) {
    // Audit B-M12: a malformed tiers_json / receivers_json must be a
    // validation error that changes NOTHING — never an empty list
    // that wipes the coin's tiers and receivers on save.
    let admin = make_user("b12-admin@telegram.local", true).await;
    app.post("/admin/coins/new/")
        .acting_as(&admin)
        .form([
            ("name", "GuardCoin"),
            ("description", "desc"),
            ("is_active", "true"),
            ("order", "1"),
            ("require_sender_token", "false"),
            ("sender_token_label", "Coupon"),
            ("tiers_json", r#"[{"min_k":"1","max_k":"10","price_per_k":"50.00"}]"#),
            ("receivers_json", r#"[{"username":"@recv","note":"main"}]"#),
        ])
        .await
        .assert_redirect_to("/admin/coins/");
    let coin = Coin::query().first().await.expect("query").expect("coin");

    let edit = format!("/admin/coins/{}/edit/", coin.id);
    for (tiers_json, receivers_json) in [
        ("not-json", r#"[{"username":"@recv","note":"main"}]"#),
        (r#"[{"min_k":"1","max_k":"10","price_per_k":"50.00"}]"#, "{broken"),
    ] {
        app.post(&edit)
            .acting_as(&admin)
            .form([
                ("name", "GuardCoin"),
                ("description", "desc"),
                ("is_active", "true"),
                ("order", "1"),
                ("require_sender_token", "false"),
                ("sender_token_label", "Coupon"),
                ("tiers_json", tiers_json),
                ("receivers_json", receivers_json),
            ])
            .await
            .assert_redirect_to(&edit);
        assert_eq!(
            PriceTier::query().count().await.expect("count"),
            1,
            "tiers wiped by {tiers_json}"
        );
        assert_eq!(
            app::models::ReceiverAccount::query().count().await.expect("count"),
            1,
            "receivers wiped by {receivers_json}"
        );
    }
}

// ── Decision D1: admin props expose the group-send marker states ────

#[laravel::test]
async fn order_detail_props_expose_group_send_states(app: Application) {
    let admin = make_user("d1-admin@telegram.local", true).await;
    let coin = make_coin().await;

    let cases: [(&str, &str, &str, Option<&str>, &str); 5] = [
        // (order_id, persisted state, file_id, error, expected display)
        ("MIH-D1SEND01", Order::GROUP_SEND_SENDING, "", None, "sending"),
        ("MIH-D1SENT01", Order::GROUP_SEND_SENT, "SHOT_ID", None, "sent"),
        (
            "MIH-D1FAIL01",
            Order::GROUP_SEND_FAILED,
            "",
            Some("Forbidden: bot is not a member"),
            "failed",
        ),
        // Legacy inline-era rows: empty marker, derived display state.
        ("MIH-D1LEGS01", "", "OLD_SHOT_ID", None, "sent"),
        ("MIH-D1LEGF01", "", "", Some("chat not found"), "failed"),
    ];
    for (order_id, state, file_id, error, expected) in cases {
        create!(Order {
            order_id: order_id.to_string(),
            coin_id: coin.id,
            telegram_username: "@seller",
            coin_amount: "5000".parse::<laravel::numeric::Decimal>().expect("decimal"),
            total_amount: "250.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
            status: Order::STATUS_PENDING.to_string(),
            screenshot_telegram_file_id: file_id.to_string(),
            group_send_error: error.map(str::to_string),
            group_send_state: state.to_string(),
            group_send_started_at: Some::<laravel::time::Timestamp>(laravel::now().into()),
        })
        .await
        .expect("order");

        app.get(format!("/admin/orders/{order_id}/"))
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Admin/OrderDetail")
            .equals("order.group_send_state", expected);
    }

    // The list carries the marker too (newest first: legacy-failed on top).
    app.get("/admin/orders/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Orders")
        .equals("orders.0.group_send_state", "failed")
        .equals("orders.4.group_send_state", "sending");
}
