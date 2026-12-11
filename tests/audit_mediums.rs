//! Audit 2026-12-09 open Mediums, fixed 2026-12-11: B-M9 toggle /
//! reorder atomicity, B-M10 get-or-create race, B-M13 webhook
//! update_id dedup, P-M1 media proxy cache/streaming, P-M5 set-based
//! cascade deletes, P-M7 bulk notifications via queue, D-M4 security
//! headers — plus the change-password audit's password-rule fixes.

use laravel::http::client::{self, Request};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::civil::Time;
use serde_json::json;

use app::jobs::notify_order_statuses::NotifyOrderStatuses;
use app::models::{
    Coin, GlobalPaymentMethod, Order, OrderPayment, PriceTier, ProcessedTelegramUpdate, Submission, SubmissionLine,
    SubmissionPayment, SubmissionSession, TelegramProfile, User,
};
use app::services::telegram::{self, TelegramUserData};

async fn make_user(email: &str, is_admin: bool) -> User {
    create!(User {
        name: "Person",
        email: email.to_string(),
        password: laravel::hash::make("old-password-1").await.expect("hash"),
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

fn app_with_telegram() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .with_env("TELEGRAM_WEBHOOK_SECRET", "test-secret")
        .create()
}

fn app_with_https_url() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://example.com")
        .create()
}

// ── B-M9: toggles + reorder ────────────────────────────────────────

#[laravel::test]
async fn coin_toggles_flip_once_per_click(app: Application) {
    let admin = make_user("toggle-admin@telegram.local", true).await;
    let coin = make_coin("ToggleCoin", 1).await;

    for expected in [true, false, true] {
        app.post(format!("/admin/coins/{}/toggle-hidden/", coin.id))
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_json(json!({ "ok": true, "value": expected }));
    }
    let stored = Coin::find(coin.id).await.expect("query").expect("coin");
    assert!(stored.is_hidden);

    for expected in [true, false] {
        let response = app
            .post(format!("/admin/coins/{}/toggle-sender-token/", coin.id))
            .acting_as(&admin)
            .await;
        response.assert_ok();
        assert_eq!(response.json()["value"], json!(expected));
    }
    let stored = Coin::find(coin.id).await.expect("query").expect("coin");
    assert!(!stored.require_sender_token);
}

#[laravel::test]
async fn session_toggle_flips_once_per_click(app: Application) {
    let admin = make_user("session-toggle-admin@telegram.local", true).await;
    let session = create!(SubmissionSession {
        title: "Toggle Session",
        description: "",
        open_time: Time::new(0, 0, 0, 0).expect("open"),
        close_time: Time::new(23, 59, 0, 0).expect("close"),
        is_active: true,
    })
    .await
    .expect("session");

    app.post(format!("/admin/sessions/{}/toggle/", session.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/sessions/");
    let stored = SubmissionSession::find(session.id)
        .await
        .expect("query")
        .expect("session");
    assert!(!stored.is_active);

    app.post(format!("/admin/sessions/{}/toggle/", session.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/sessions/");
    let stored = SubmissionSession::find(session.id)
        .await
        .expect("query")
        .expect("session");
    assert!(stored.is_active);
}

#[laravel::test]
async fn reorder_applies_and_stale_payload_is_refused(app: Application) {
    let admin = make_user("reorder-admin@telegram.local", true).await;
    let first = make_coin("FirstCoin", 0).await;
    let second = make_coin("SecondCoin", 1).await;

    app.post("/admin/coins/reorder/")
        .acting_as(&admin)
        .json(json!({ "coin_ids": [second.id, first.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));
    let stored_first = Coin::find(first.id).await.expect("query").expect("coin");
    let stored_second = Coin::find(second.id).await.expect("query").expect("coin");
    assert_eq!(stored_second.order, 0);
    assert_eq!(stored_first.order, 1);

    // A payload that no longer matches the visible set changes nothing.
    app.post("/admin/coins/reorder/")
        .acting_as(&admin)
        .json(json!({ "coin_ids": [first.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": false, "error": "Coin list changed — reload and try again" }));
    let stored_first = Coin::find(first.id).await.expect("query").expect("coin");
    assert_eq!(stored_first.order, 1);
}

// ── B-M10: get-or-create race ──────────────────────────────────────

#[laravel::test]
async fn get_or_create_adopts_orphan_user_and_is_idempotent(_app: Application) {
    // The pre-fix race could leave a synthetic user with no profile;
    // first contact must adopt it, not 500 on its unique email.
    let orphan = create!(User {
        name: "Orphan",
        email: "tg_777001@telegram.local".to_string(),
        password: laravel::hash::make("unused-password").await.expect("hash"),
        is_admin: false,
    })
    .await
    .expect("orphan");

    let data = TelegramUserData {
        id: 777001,
        username: "orphan".to_string(),
        first_name: "Orphan".to_string(),
        last_name: String::new(),
        language_code: "en".to_string(),
        is_premium: false,
    };
    let (user, profile, created) = telegram::get_or_create_telegram_user(&data).await.expect("adopt");
    assert!(created);
    assert_eq!(user.id, orphan.id);
    assert_eq!(profile.user_id, orphan.id as i64);

    // Second contact returns the same pair, creating nothing.
    let (user2, profile2, created2) = telegram::get_or_create_telegram_user(&data).await.expect("again");
    assert!(!created2);
    assert_eq!(user2.id, orphan.id);
    assert_eq!(profile2.id, profile.id);
    assert_eq!(TelegramProfile::query().count().await.expect("count"), 1);
    assert_eq!(User::query().count().await.expect("count"), 1);
}

// ── B-M13: webhook update_id dedup ─────────────────────────────────

#[laravel::test(app = app_with_telegram)]
async fn duplicate_webhook_update_runs_once(app: Application) {
    let http = client::fake();
    let update = json!({
        "update_id": 424242,
        "message": {
            "message_id": 10,
            "text": "/start",
            "chat": { "id": 555002, "type": "private" },
            "from": { "id": 555002, "username": "dup", "first_name": "Dup" },
        },
    });

    app.post("/coins/telegram/webhook/")
        .header("x-telegram-bot-api-secret-token", "test-secret")
        .json(update.clone())
        .await
        .assert_ok();
    // Telegram redelivers the identical update: acknowledged, but
    // the welcome message is not sent a second time.
    app.post("/coins/telegram/webhook/")
        .header("x-telegram-bot-api-secret-token", "test-secret")
        .json(update)
        .await
        .assert_ok();

    assert_eq!(TelegramProfile::query().count().await.expect("count"), 1);
    http.assert_sent_count(1);
    let row = ProcessedTelegramUpdate::query()
        .filter(ProcessedTelegramUpdate::update_id.eq(424242_i64))
        .first()
        .await
        .expect("query")
        .expect("dedup row");
    assert!(row.completed_at.is_some());
}

#[laravel::test]
async fn in_flight_webhook_claim_asks_telegram_to_redeliver(app: Application) {
    let _http = client::fake();
    // A claim with no completion stamp = another request owns it.
    create!(ProcessedTelegramUpdate {
        update_id: 424243_i64,
        completed_at: None,
    })
    .await
    .expect("claim");

    app.post("/coins/telegram/webhook/")
        .json(json!({
            "update_id": 424243,
            "message": {
                "message_id": 11,
                "text": "/start",
                "chat": { "id": 555003, "type": "private" },
                "from": { "id": 555003, "username": "busy", "first_name": "Busy" },
            },
        }))
        .await
        .assert_status(503);
    assert_eq!(TelegramProfile::query().count().await.expect("count"), 0);
}

// ── P-M1: media proxy cache + streaming ────────────────────────────

#[laravel::test(app = app_with_telegram)]
async fn coin_photo_proxy_caches_file_path_resolution(app: Application) {
    let http = client::fake().with("api.telegram.org/*", |request: &Request| {
        if request.url().contains("getFile") {
            client::response().json(json!({
                "ok": true,
                "result": { "file_path": "photos/coin_1.jpg" }
            }))
        } else {
            client::response()
                .header("content-type", "image/jpeg")
                .body("FAKE-JPEG-BYTES")
        }
    });
    let coin = create!(Coin {
        name: "CacheCoin",
        description: "",
        is_active: true,
        order: 1,
        image_file_id: Some("CACHE_FILE_ID".to_string()),
    })
    .await
    .expect("coin");

    for _ in 0..2 {
        app.get(format!("/media/coins/{}", coin.id))
            .await
            .assert_ok()
            .assert_header("content-type", "image/jpeg")
            .assert_header("cache-control", "public, max-age=3600")
            .assert_see("FAKE-JPEG-BYTES");
    }
    // Two views = one getFile + two downloads, not two of each.
    http.assert_sent_count(3);
}

// ── P-M5: set-based cascade deletes ────────────────────────────────

async fn make_order(coin: &Coin, order_id: &str, status: &str) -> Order {
    let order = create!(Order {
        order_id: order_id.to_string(),
        coin_id: coin.id,
        telegram_username: "@seller",
        coin_amount: "5000".parse::<laravel::numeric::Decimal>().expect("decimal"),
        total_amount: "250.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
        status: status.to_string(),
    })
    .await
    .expect("order");
    let global = create!(GlobalPaymentMethod {
        name: format!("bKash-{order_id}"),
        description: "",
        is_active: true,
    })
    .await
    .expect("global method");
    create!(OrderPayment {
        order_id: order.id,
        payment_method_id: global.id,
        user_number: "01700000000".to_string(),
        amount: "250.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
        is_global: true,
    })
    .await
    .expect("payment");
    order
}

#[laravel::test]
async fn coin_delete_cascades_orders_payments_and_tiers(app: Application) {
    let admin = make_user("coin-delete-admin@telegram.local", true).await;
    let coin = make_coin("DoomedCoin", 1).await;
    let keep = make_coin("KeepCoin", 2).await;
    make_order(&coin, "MIH-DEL001", "approved").await;
    make_order(&coin, "MIH-DEL002", "pending").await;
    make_order(&keep, "MIH-KEEP01", "approved").await;
    create!(PriceTier {
        coin_id: coin.id,
        min_amount: "1000".parse::<laravel::numeric::Decimal>().expect("decimal"),
        max_amount: "9000".parse::<laravel::numeric::Decimal>().expect("decimal"),
        price_per_k: "45".parse::<laravel::numeric::Decimal>().expect("decimal"),
    })
    .await
    .expect("tier");

    app.post(format!("/admin/coins/{}/delete/", coin.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/coins/");

    assert!(Coin::find(coin.id).await.expect("query").is_none());
    assert_eq!(Order::query().count().await.expect("count"), 1);
    assert_eq!(OrderPayment::query().count().await.expect("count"), 1);
    assert_eq!(PriceTier::query().count().await.expect("count"), 0);
}

#[laravel::test]
async fn coins_delete_orders_only_matching_status(app: Application) {
    let admin = make_user("bulk-delete-admin@telegram.local", true).await;
    let coin = make_coin("BulkDeleteCoin", 1).await;
    make_order(&coin, "MIH-BD0001", "approved").await;
    make_order(&coin, "MIH-BD0002", "approved").await;
    make_order(&coin, "MIH-BD0003", "pending").await;

    app.post("/admin/coins/delete-orders/")
        .acting_as(&admin)
        .json(json!({ "status": "approved", "coin_ids": [coin.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "deleted": 2, "coins": 1 }));

    assert_eq!(Order::query().count().await.expect("count"), 1);
    assert_eq!(OrderPayment::query().count().await.expect("count"), 1);
}

#[laravel::test]
async fn submissions_delete_except_last_cascades(app: Application) {
    let admin = make_user("sub-delete-admin@telegram.local", true).await;
    let session = create!(SubmissionSession {
        title: "Delete Session",
        description: "",
        open_time: Time::new(0, 0, 0, 0).expect("open"),
        close_time: Time::new(23, 59, 0, 0).expect("close"),
        is_active: true,
    })
    .await
    .expect("session");
    for n in 0..3 {
        let submission = create!(Submission {
            session_id: session.id,
            target_date: laravel::now().date(),
            telegram_username: format!("@user{n}"),
            user_id: Some(admin.id as i64),
            id_count: 1_i64,
            uploaded_file_name: "work.xlsx",
            submitted_at: laravel::now(),
        })
        .await
        .expect("submission");
        create!(SubmissionLine {
            submission_id: submission.id,
            username: format!("row{n}"),
            row_data: json!({ "Username": format!("row{n}") }),
            is_duplicate: false,
        })
        .await
        .expect("line");
        let global = create!(GlobalPaymentMethod {
            name: format!("bKash-sub-{n}"),
            description: "",
            is_active: true,
        })
        .await
        .expect("global method");
        create!(SubmissionPayment {
            submission_id: submission.id,
            payment_method_id: global.id,
            payment_number: "01700000000".to_string(),
            is_global: true,
        })
        .await
        .expect("payment");
    }

    app.post("/admin/submissions/delete-except-last/")
        .acting_as(&admin)
        .form([("keep_last", "1")])
        .await
        .assert_redirect_to("/admin/submissions/");

    assert_eq!(Submission::query().count().await.expect("count"), 1);
    assert_eq!(SubmissionLine::query().count().await.expect("count"), 1);
    assert_eq!(SubmissionPayment::query().count().await.expect("count"), 1);
}

// ── P-M7: bulk notifications via queue ─────────────────────────────

#[laravel::test]
async fn bulk_action_dispatches_notification_job(app: Application) {
    let queue = queue::fake();
    let admin = make_user("bulk-queue-admin@telegram.local", true).await;
    let coin = make_coin("BulkQueueCoin", 1).await;
    let first = make_order(&coin, "MIH-BQ0001", "pending").await;
    let second = make_order(&coin, "MIH-BQ0002", "pending").await;
    let decided = make_order(&coin, "MIH-BQ0003", "approved").await;

    app.post("/admin/orders/bulk/")
        .acting_as(&admin)
        .json(json!({ "action": "cancel", "order_ids": [first.id, second.id, decided.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "updated": 2 }));

    // One job carrying exactly the transitioned orders.
    queue.assert_pushed_times::<NotifyOrderStatuses>(1);
    queue.assert_pushed_where::<NotifyOrderStatuses>(|job| job.order_ids == vec![first.id, second.id]);
}

// ── D-M4: security headers ─────────────────────────────────────────

#[laravel::test]
async fn security_headers_present_and_hsts_only_on_https(app: Application) {
    app.get("/require-telegram/")
        .await
        .assert_ok()
        .assert_header("referrer-policy", "strict-origin-when-cross-origin")
        .assert_header_missing("strict-transport-security");

    // Bare /admin keeps framing protection like /admin/*.
    app.get("/admin")
        .await
        .assert_redirect_to("/admin/login/")
        .assert_header("x-frame-options", "SAMEORIGIN");
}

// ── Change-password audit: password rules ──────────────────────────

#[laravel::test]
async fn change_password_rejects_short_multibyte_and_overlong_passwords(app: Application) {
    let admin = make_user("rules-admin@telegram.local", true).await;

    // 4 Bengali characters = 12 bytes: passed the old byte count.
    app.post("/admin/security/change-password/")
        .acting_as(&admin)
        .form([
            ("current_password", "old-password-1"),
            ("password", "কককক"),
            ("password_confirmation", "কককক"),
        ])
        .await
        .assert_redirect_to("/admin/security/");

    // Past bcrypt's 72-byte input limit the tail is silently ignored.
    let overlong = "a".repeat(73);
    app.post("/admin/security/change-password/")
        .acting_as(&admin)
        .form([
            ("current_password", "old-password-1"),
            ("password", overlong.as_str()),
            ("password_confirmation", overlong.as_str()),
        ])
        .await
        .assert_redirect_to("/admin/security/");

    // Re-using the current password is refused.
    app.post("/admin/security/change-password/")
        .acting_as(&admin)
        .form([
            ("current_password", "old-password-1"),
            ("password", "old-password-1"),
            ("password_confirmation", "old-password-1"),
        ])
        .await
        .assert_redirect_to("/admin/security/");

    let stored = User::find(admin.id).await.expect("query").expect("user");
    assert!(laravel::hash::check("old-password-1", &stored.password).await);
}

#[laravel::test(app = app_with_https_url)]
async fn hsts_sent_when_public_url_is_https(app: Application) {
    // The tunnel deployment: TLS terminates at ngrok, APP_URL is the
    // https public URL, so HSTS must be present.
    app.get("/require-telegram/")
        .await
        .assert_ok()
        .assert_header("strict-transport-security", "max-age=31536000")
        .assert_header("referrer-policy", "strict-origin-when-cross-origin");
}
