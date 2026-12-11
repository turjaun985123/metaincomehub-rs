//! Deep backend analysis wave (2026-12-11): admin SSE realtime stream
//! auth + emission, site-chrome cache invalidation, batched coin
//! views / dashboard counts behaviour, gzip compression.

use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{Broadcast, Coin, Order, PriceTier, ReceiverAccount, SocialLink, TelegramProfile, User};

async fn make_user(email: &str, is_admin: bool) -> User {
    create!(User {
        name: "Person",
        email: email.to_string(),
        password: "secret-password",
        is_admin,
    })
    .await
    .expect("user")
}

async fn make_coin(name: &str, order: i64) -> Coin {
    create!(Coin {
        name: name.to_string(),
        description: "",
        is_active: true,
        order,
    })
    .await
    .expect("coin")
}

async fn make_order(coin: &Coin, order_id: &str, status: &str) -> Order {
    create!(Order {
        order_id: order_id.to_string(),
        coin_id: coin.id,
        telegram_username: "@buyer",
        coin_amount: "5000".parse::<laravel::numeric::Decimal>().expect("decimal"),
        total_amount: "250.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
        status: status.to_string(),
    })
    .await
    .expect("order")
}

// ── SSE realtime stream ─────────────────────────────────────────────

#[laravel::test]
async fn admin_events_stream_requires_admin(app: Application) {
    // Guest: the panel gate sends them to the login page, no stream.
    app.get("/admin/events/").await.assert_redirect_to("/admin/login/");

    // Signed-in non-admin: 403, no events leak.
    let member = make_user("events-member@telegram.local", false).await;
    app.get("/admin/events/?max_ticks=1")
        .acting_as(&member)
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn admin_events_stream_emits_snapshot(app: Application) {
    let admin = make_user("events-admin@telegram.local", true).await;
    let coin = make_coin("EventCoin", 1).await;
    let pending = make_order(&coin, "MIH-EVENT1", Order::STATUS_PENDING).await;
    let _approved = make_order(&coin, "MIH-EVENT2", Order::STATUS_APPROVED).await;
    let broadcast = create!(Broadcast {
        sender_user_id: Some(admin.id as i64),
        text: "hello".to_string(),
        photo_file_id: None,
        status: Broadcast::STATUS_SENDING.to_string(),
        total_count: 10,
        sent_count: 4,
        failed_count: 1,
    })
    .await
    .expect("broadcast");

    let response = app.get("/admin/events/?max_ticks=1").acting_as(&admin).await;
    response
        .assert_ok()
        .assert_header("content-type", "text/event-stream");
    let body = response.text();
    assert!(body.contains("event: orders"), "orders event missing: {body}");
    assert!(body.contains("\"pending\":1"), "pending count wrong: {body}");
    assert!(
        body.contains(&format!("\"latest_order_id\":{}", _approved.id)),
        "latest order id wrong: {body}"
    );
    assert!(body.contains("event: broadcast"), "broadcast event missing: {body}");
    assert!(
        body.contains(&format!("\"id\":{}", broadcast.id)),
        "broadcast id: {body}"
    );
    assert!(body.contains("\"sent\":4"), "broadcast progress wrong: {body}");
    let _ = pending;
}

// ── Site-chrome cache ───────────────────────────────────────────────

#[laravel::test]
async fn social_links_cache_invalidates_on_admin_delete(app: Application) {
    let admin = make_user("cache-admin@telegram.local", true).await;
    let link = create!(SocialLink {
        platform: "Telegram".to_string(),
        url: "https://t.me/example".to_string(),
        icon_class: "fa-brands fa-telegram".to_string(),
        order: 1,
        is_active: true,
    })
    .await
    .expect("social link");

    // First read populates the cache.
    let cached = app::models::cached_social_links().await.expect("cached links");
    assert_eq!(cached.len(), 1);

    // A direct DB change is NOT visible until invalidation (proves
    // the value really is cached, not re-queried).
    create!(SocialLink {
        platform: "YouTube".to_string(),
        url: "https://youtube.com/@example".to_string(),
        icon_class: "fa-brands fa-youtube".to_string(),
        order: 2,
        is_active: true,
    })
    .await
    .expect("second link");
    let still_cached = app::models::cached_social_links().await.expect("cached links");
    assert_eq!(still_cached.len(), 1, "cache should serve the old list");

    // The admin delete endpoint forgets the cache: the next read is
    // fresh (deleted link gone, direct-inserted link present).
    app.post(format!("/admin/configs/socials/{}/delete/", link.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    let fresh = app::models::cached_social_links().await.expect("fresh links");
    assert_eq!(fresh.len(), 1);
    assert_eq!(fresh[0]["platform"], json!("YouTube"));
}

// ── Batched coin views + dashboard counts ───────────────────────────

#[laravel::test]
async fn coins_home_batches_tiers_and_receivers(app: Application) {
    let user = make_user("batch-buyer@telegram.local", false).await;
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 777002,
        username: "batchbuyer",
    })
    .await
    .expect("profile");

    for (name, order) in [("AlphaCoin", 1), ("BetaCoin", 2)] {
        let coin = make_coin(name, order).await;
        create!(PriceTier {
            coin_id: coin.id,
            min_amount: laravel::numeric::Decimal::from(1000),
            max_amount: laravel::numeric::Decimal::from(10000),
            price_per_k: "50.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
        })
        .await
        .expect("tier");
        create!(ReceiverAccount {
            coin_id: coin.id,
            username: format!("@{name}Receiver"),
            note: "",
        })
        .await
        .expect("receiver");
    }

    app.get("/coins/")
        .acting_as(&user)
        .with_session(json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_inertia()
        .component("Coins/Home")
        .equals("coins.0.name", "AlphaCoin")
        .equals("coins.0.receiver_accounts.0.username", "@AlphaCoinReceiver")
        .equals("coins.1.name", "BetaCoin")
        .equals("coins.1.receiver_accounts.0.username", "@BetaCoinReceiver")
        .has("coins.0.tiers.0")
        .has("coins.1.tiers.0");
}

#[laravel::test]
async fn dashboard_counts_orders_by_status(app: Application) {
    let admin = make_user("dash-admin@telegram.local", true).await;
    let coin = make_coin("DashCoin", 1).await;
    make_order(&coin, "MIH-DASH1", Order::STATUS_PENDING).await;
    make_order(&coin, "MIH-DASH2", Order::STATUS_PENDING).await;
    make_order(&coin, "MIH-DASH3", Order::STATUS_APPROVED).await;
    make_order(&coin, "MIH-DASH4", Order::STATUS_CANCELLED).await;

    app.get("/admin/")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Dashboard")
        .equals("stats.orders_pending", 2)
        .equals("stats.orders_approved", 1)
        .equals("stats.orders_cancelled", 1)
        .equals("recent_orders.0.order_id", "MIH-DASH4")
        .equals("recent_orders.0.coin_name", "DashCoin");
}

// ── Compression ─────────────────────────────────────────────────────

#[laravel::test]
async fn responses_are_gzipped_when_accepted(app: Application) {
    let admin = make_user("gzip-admin@telegram.local", true).await;
    app.get("/admin/")
        .acting_as(&admin)
        .header("accept-encoding", "gzip")
        .await
        .assert_ok()
        .assert_header("content-encoding", "gzip");
}
