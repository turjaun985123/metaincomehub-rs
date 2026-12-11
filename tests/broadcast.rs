use laravel::http::client::{self, Attachment, Request};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{BotAdminSession, Broadcast, BroadcastDelivery, TelegramProfile, User};
use app::services::broadcast;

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

async fn make_profile(user: &User, telegram_id: i64, is_banned: bool, bot_blocked: bool) -> TelegramProfile {
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id,
        username: format!("user{telegram_id}"),
        is_banned,
        bot_blocked,
    })
    .await
    .expect("profile")
}

#[laravel::test]
async fn audience_excludes_banned_and_blocked_profiles(_app: Application) {
    let user = make_user("aud@telegram.local", false).await;
    make_profile(&user, 111, false, false).await;
    make_profile(&user, 222, true, false).await;
    make_profile(&user, 333, false, true).await;

    let created = broadcast::create_broadcast(Some(user.id as i64), 0, "hello", Broadcast::STATUS_QUEUED, None)
        .await
        .expect("broadcast");
    assert_eq!(created.total_count, 1);
    let deliveries = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(created.id))
        .get()
        .await
        .expect("deliveries");
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].chat_id, 111);
}

#[laravel::test]
async fn chunk_sends_marks_blocked_and_completes(_app: Application) {
    let user = make_user("chunk@telegram.local", false).await;
    make_profile(&user, 111, false, false).await;
    let blocked_profile = make_profile(&user, 222, false, false).await;

    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        if request.data()["chat_id"] == json!(222) {
            client::response().status(403).json(json!({
                "ok": false, "error_code": 403,
                "description": "Forbidden: bot was blocked by the user",
            }))
        } else {
            client::response().json(json!({ "ok": true, "result": {} }))
        }
    });

    let created = broadcast::create_broadcast(Some(user.id as i64), 0, "hello all", Broadcast::STATUS_QUEUED, None)
        .await
        .expect("broadcast");
    let result = broadcast::process_chunk("123456:fake-token", created.id, 100)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 2);
    assert!(!result.remaining);

    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.status, Broadcast::STATUS_COMPLETED);
    assert_eq!(after.sent_count, 1);
    assert_eq!(after.blocked_count, 1);

    // The 403 profile is now marked unreachable for future audiences.
    let profile = TelegramProfile::find(blocked_profile.id)
        .await
        .expect("query")
        .expect("profile");
    assert!(profile.bot_blocked);
}

#[laravel::test]
async fn rate_limit_retries_after_retry_after(_app: Application) {
    let user = make_user("rl@telegram.local", false).await;
    make_profile(&user, 111, false, false).await;

    let _http = client::fake().with(
        "api.telegram.org/*",
        client::sequence()
            .push(client::response().status(429).json(json!({
                "ok": false, "error_code": 429, "description": "Too Many Requests",
                "parameters": { "retry_after": 0 },
            })))
            .push(json!({ "ok": true, "result": {} })),
    );

    let created = broadcast::create_broadcast(Some(user.id as i64), 0, "slow down", Broadcast::STATUS_QUEUED, None)
        .await
        .expect("broadcast");
    let result = broadcast::process_chunk("123456:fake-token", created.id, 100)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 1);

    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.sent_count, 1);
    assert_eq!(after.status, Broadcast::STATUS_COMPLETED);
}

#[laravel::test]
async fn resume_only_touches_queued_deliveries(_app: Application) {
    let user = make_user("resume@telegram.local", false).await;
    make_profile(&user, 111, false, false).await;
    make_profile(&user, 222, false, false).await;

    let created = broadcast::create_broadcast(Some(user.id as i64), 0, "resume me", Broadcast::STATUS_QUEUED, None)
        .await
        .expect("broadcast");
    // Simulate a previous run that already delivered to the first user.
    let mut deliveries = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(created.id))
        .order_by(BroadcastDelivery::id.asc())
        .get()
        .await
        .expect("deliveries");
    let mut first = deliveries.remove(0);
    update!(first {
        status: BroadcastDelivery::STATUS_SENT.to_string(),
    })
    .await
    .expect("mark sent");
    let mut b = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    update!(b { sent_count: 1 }).await.expect("counter");

    let http = client::fake().with("api.telegram.org/*", json!({ "ok": true, "result": {} }));
    let result = broadcast::process_chunk("123456:fake-token", created.id, 100)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 1);
    http.assert_sent_count(1);

    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.sent_count, 2);
    assert_eq!(after.status, Broadcast::STATUS_COMPLETED);
}

#[laravel::test]
async fn chunk_delivers_full_audience_in_parallel(_app: Application) {
    let user = make_user("wide@telegram.local", false).await;
    for i in 0..60i64 {
        make_profile(&user, 10_000 + i, false, false).await;
    }
    let http = client::fake().with("api.telegram.org/*", json!({ "ok": true, "result": {} }));

    let created = broadcast::create_broadcast(
        Some(user.id as i64),
        0,
        "hello everyone",
        Broadcast::STATUS_QUEUED,
        None,
    )
    .await
    .expect("broadcast");
    assert_eq!(created.total_count, 60);

    let started = std::time::Instant::now();
    let result = broadcast::process_chunk("123456:fake-token", created.id, 250)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 60);
    assert!(!result.remaining);
    http.assert_sent_count(60);
    // Sends start ~34 ms apart through the pacer, so a 60-user audience
    // is fully delivered in about two seconds of send starts — the old
    // sequential loop paid a full round trip per user on top of pacing.
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "chunk took {:?}",
        started.elapsed()
    );

    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.status, Broadcast::STATUS_COMPLETED);
    assert_eq!(after.sent_count, 60);
    assert_eq!(after.failed_count, 0);
    assert_eq!(after.blocked_count, 0);
    let sent = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(created.id))
        .filter(BroadcastDelivery::status.eq(BroadcastDelivery::STATUS_SENT.to_string()))
        .count()
        .await
        .expect("count");
    assert_eq!(sent, 60);
}

#[laravel::test]
async fn rate_limit_mid_run_still_delivers_everyone(_app: Application) {
    let user = make_user("rlwide@telegram.local", false).await;
    for i in 0..10i64 {
        make_profile(&user, 20_000 + i, false, false).await;
    }

    // The first three sends of the run (whichever deliveries they belong
    // to) hit a 429; every later request succeeds. Deliveries that were
    // rate-limited must retry after the pause and still land — nobody is
    // dropped and the run does not restart.
    let rate_limited = || {
        client::response().status(429).json(json!({
            "ok": false, "error_code": 429, "description": "Too Many Requests",
            "parameters": { "retry_after": 0 },
        }))
    };
    let http = client::fake().with(
        "api.telegram.org/*",
        client::sequence()
            .push(rate_limited())
            .push(rate_limited())
            .push(rate_limited())
            .when_empty(json!({ "ok": true, "result": {} })),
    );

    let created = broadcast::create_broadcast(Some(user.id as i64), 0, "important", Broadcast::STATUS_QUEUED, None)
        .await
        .expect("broadcast");
    let result = broadcast::process_chunk("123456:fake-token", created.id, 250)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 10);
    assert!(!result.remaining);
    assert!(result.rate_limited_for.is_none());
    // 10 deliveries + exactly the 3 rate-limited retries.
    http.assert_sent_count(13);

    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.status, Broadcast::STATUS_COMPLETED);
    assert_eq!(after.sent_count, 10);
    let queued_left = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(created.id))
        .filter(BroadcastDelivery::status.eq(BroadcastDelivery::STATUS_QUEUED.to_string()))
        .count()
        .await
        .expect("count");
    assert_eq!(queued_left, 0);
}

/// Real Telegram update_ids are unique per update (the webhook now
/// dedupes on them, audit B-M13), so fixtures must not reuse one.
fn next_update_id() -> i64 {
    use std::sync::atomic::{AtomicI64, Ordering};
    static NEXT: AtomicI64 = AtomicI64::new(1_000_000);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn webhook_message(telegram_id: i64, text: &str) -> serde_json::Value {
    json!({
        "update_id": next_update_id(),
        "message": {
            "message_id": 10,
            "from": { "id": telegram_id, "first_name": "Boss" },
            "chat": { "id": telegram_id, "type": "private" },
            "text": text,
        },
    })
}

#[laravel::test]
async fn bot_admin_login_and_broadcast_flow(app: Application) {
    let _http = client::fake();
    let admin = make_user("boss@telegram.local", true).await;
    let fan = make_user("fan@telegram.local", false).await;
    make_profile(&fan, 555, false, false).await;
    let _ = admin;

    // Bare /admin: instructions only, no session.
    app.post("/coins/telegram/webhook/")
        .body(webhook_message(999, "/admin").to_string())
        .header("content-type", "application/json")
        .await
        .assert_ok();
    assert_eq!(BotAdminSession::query().count().await.expect("count"), 0);

    // Wrong password: still no session.
    app.post("/coins/telegram/webhook/")
        .body(webhook_message(999, "/admin boss@telegram.local wrong-pass").to_string())
        .header("content-type", "application/json")
        .await
        .assert_ok();
    assert_eq!(BotAdminSession::query().count().await.expect("count"), 0);

    // Correct admin credentials: session opens.
    app.post("/coins/telegram/webhook/")
        .body(webhook_message(999, "/admin boss@telegram.local password-password").to_string())
        .header("content-type", "application/json")
        .await
        .assert_ok();
    assert_eq!(BotAdminSession::query().count().await.expect("count"), 1);

    // /broadcast creates a pending broadcast awaiting confirmation.
    app.post("/coins/telegram/webhook/")
        .body(webhook_message(999, "/broadcast hello everyone").to_string())
        .header("content-type", "application/json")
        .await
        .assert_ok();
    let pending = Broadcast::query().first().await.expect("query").expect("broadcast");
    assert_eq!(pending.status, Broadcast::STATUS_AWAITING_CONFIRMATION);
    assert_eq!(pending.total_count, 1);
    assert_eq!(pending.text, "hello everyone");
}

#[laravel::test]
async fn broadcast_requires_admin_session_in_bot(app: Application) {
    let _http = client::fake();
    app.post("/coins/telegram/webhook/")
        .body(webhook_message(4242, "/broadcast sneaky").to_string())
        .header("content-type", "application/json")
        .await
        .assert_ok();
    assert_eq!(Broadcast::query().count().await.expect("count"), 0);
}

#[laravel::test]
async fn web_admin_broadcast_compose_confirm_flow(app: Application) {
    let _http = client::fake();
    let plain = make_user("plain2@telegram.local", false).await;
    app.get("/admin/broadcast/").acting_as(&plain).await.assert_forbidden();

    let admin = make_user("webboss@telegram.local", true).await;
    let fan = make_user("fan2@telegram.local", false).await;
    make_profile(&fan, 777, false, false).await;

    app.post("/admin/broadcast/")
        .acting_as(&admin)
        .form([("text", "site announcement")])
        .await
        .assert_redirect();

    let draft = Broadcast::query().first().await.expect("query").expect("draft");
    assert_eq!(draft.status, Broadcast::STATUS_DRAFT);
    assert_eq!(draft.total_count, 1);

    app.post(format!("/admin/broadcast/{}/send/", draft.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    // The test queue runs jobs inline, so the confirmed broadcast has
    // already been fully processed by the time the send POST returns.
    // (Per-delivery counting is asserted by the engine tests, which
    // drive process_chunk directly under the HTTP fake; the queue
    // runner's task does not share the test's fake registry.)
    let queued = Broadcast::find(draft.id).await.expect("query").expect("broadcast");
    assert_eq!(queued.status, Broadcast::STATUS_COMPLETED);
    assert_eq!(queued.sent_count + queued.failed_count + queued.blocked_count, 1);
}

// ── Workstream J: photo broadcasts ────────────────────────────────────

/// Photo broadcasts are composed with the bot configured (the photo is
/// uploaded once to Group 1 at compose time).
fn app_with_telegram() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .with_env("TELEGRAM_GROUP_CHAT_ID", "-1001234567890")
        .create()
}

#[laravel::test(app = app_with_telegram)]
async fn photo_broadcast_creation_uploads_once_and_stores_file_id(app: Application) {
    let http = client::fake().with("api.telegram.org/*", |request: &Request| {
        if request.url().contains("sendPhoto") {
            client::response().json(json!({
                "ok": true,
                "result": { "message_id": 7, "photo": [
                    { "file_id": "SMALL_ID", "width": 90, "height": 90 },
                    { "file_id": "BIG_ID", "width": 1280, "height": 720 }
                ] }
            }))
        } else {
            client::response().json(json!({ "ok": true, "result": {} }))
        }
    });
    let admin = make_user("photo-admin@telegram.local", true).await;
    make_profile(&admin, 555, false, false).await;

    app.post("/admin/broadcast/")
        .acting_as(&admin)
        .form([("text", "Sale starts now")])
        .attach("photo", Attachment::fake_image("promo.png", 96, 96))
        .await
        .assert_redirect();

    // One upload to Group 1, nothing else.
    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.url().contains("sendPhoto")
            && request.data()["chat_id"] == json!("-1001234567890")
            && request.has_file("photo", "promo.png")
    });

    let created = Broadcast::query().first().await.expect("query").expect("broadcast");
    assert_eq!(created.photo_file_id.as_deref(), Some("BIG_ID"));
    assert_eq!(created.text, "Sale starts now");
    assert_eq!(created.status, Broadcast::STATUS_DRAFT);
    assert_eq!(created.total_count, 1);
}

#[laravel::test(app = app_with_telegram)]
async fn photo_broadcast_rejects_caption_over_1024_chars(app: Application) {
    let http = client::fake().with("api.telegram.org/*", json!({ "ok": true, "result": {} }));
    let admin = make_user("cap-admin@telegram.local", true).await;
    let long_caption = "x".repeat(1025);

    app.post("/admin/broadcast/")
        .acting_as(&admin)
        .form([("text", long_caption.as_str())])
        .attach("photo", Attachment::fake_image("promo.png", 96, 96))
        .await
        .assert_redirect_to("/admin/broadcast/");

    // Rejected before any Telegram call and before any row is created.
    http.assert_sent_count(0);
    let count = Broadcast::query().count().await.expect("count");
    assert_eq!(count as i64, 0);
}

#[laravel::test]
async fn photo_deliveries_send_photo_by_file_id_with_caption(_app: Application) {
    let user = make_user("photodel@telegram.local", false).await;
    for i in 0..3i64 {
        make_profile(&user, 30_000 + i, false, false).await;
    }
    let http = client::fake().with("api.telegram.org/*", json!({ "ok": true, "result": {} }));

    let created = broadcast::create_broadcast(
        Some(user.id as i64),
        0,
        "Look at this",
        Broadcast::STATUS_QUEUED,
        Some("PHOTO_FILE_ID".to_string()),
    )
    .await
    .expect("broadcast");
    let result = broadcast::process_chunk("123456:fake-token", created.id, 250)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 3);
    http.assert_sent_count(3);
    http.assert_sent(|request| {
        request.url().contains("sendPhoto")
            && request.data()["photo"] == json!("PHOTO_FILE_ID")
            && request.data()["caption"] == json!("Look at this")
    });
    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.status, Broadcast::STATUS_COMPLETED);
    assert_eq!(after.sent_count, 3);
}

#[laravel::test]
async fn photo_broadcast_survives_rate_limit_and_reaches_everyone(_app: Application) {
    let user = make_user("photolimit@telegram.local", false).await;
    for i in 0..5i64 {
        make_profile(&user, 40_000 + i, false, false).await;
    }
    let rate_limited = || {
        client::response().status(429).json(json!({
            "ok": false, "error_code": 429, "description": "Too Many Requests",
            "parameters": { "retry_after": 0 },
        }))
    };
    let http = client::fake().with(
        "api.telegram.org/*",
        client::sequence()
            .push(rate_limited())
            .push(rate_limited())
            .when_empty(json!({ "ok": true, "result": {} })),
    );

    let created = broadcast::create_broadcast(
        Some(user.id as i64),
        0,
        "caption",
        Broadcast::STATUS_QUEUED,
        Some("PHOTO_FILE_ID".to_string()),
    )
    .await
    .expect("broadcast");
    let result = broadcast::process_chunk("123456:fake-token", created.id, 250)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 5);
    assert!(!result.remaining);
    // 5 deliveries + exactly the 2 rate-limited retries.
    http.assert_sent_count(7);
    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.status, Broadcast::STATUS_COMPLETED);
    assert_eq!(after.sent_count, 5);
}

// ── Telegram formatting (user report 2026-12-09: styles did not render) ──

/// Request payloads captured by the formatting tests' Telegram fake.
static FORMAT_SENT: std::sync::Mutex<Vec<serde_json::Value>> = std::sync::Mutex::new(Vec::new());

#[laravel::test]
async fn chunk_sends_markdown_v2_formatted_text(_app: Application) {
    let user = make_user("fmt@telegram.local", false).await;
    make_profile(&user, 111, false, false).await;

    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        FORMAT_SENT.lock().expect("lock").push(request.data().clone());
        client::response().json(json!({ "ok": true, "result": {} }))
    });

    let created = broadcast::create_broadcast(
        Some(user.id as i64),
        0,
        "**Hello** v1.0 is live!",
        Broadcast::STATUS_QUEUED,
        None,
    )
    .await
    .expect("broadcast");
    let result = broadcast::process_chunk("123456:fake-token", created.id, 100)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 1);

    let sent = FORMAT_SENT.lock().expect("lock");
    let mine: Vec<_> = sent.iter().filter(|p| p["chat_id"] == json!(111)).collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0]["parse_mode"], json!("MarkdownV2"));
    // Bold converted, plain punctuation escaped — never rejected.
    assert_eq!(mine[0]["text"], json!("*Hello* v1\\.0 is live\\!"));
}

#[laravel::test]
async fn parse_error_falls_back_to_plain_text(_app: Application) {
    let user = make_user("fmt-fallback@telegram.local", false).await;
    make_profile(&user, 333, false, false).await;

    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        let data = request.data().clone();
        FORMAT_SENT.lock().expect("lock").push(data.clone());
        if data.get("parse_mode").is_some() {
            client::response().status(400).json(json!({
                "ok": false, "error_code": 400,
                "description": "Bad Request: can't parse entities: Unsupported start tag",
            }))
        } else {
            client::response().json(json!({ "ok": true, "result": {} }))
        }
    });

    let created = broadcast::create_broadcast(
        Some(user.id as i64),
        0,
        "**Hello** everyone",
        Broadcast::STATUS_QUEUED,
        None,
    )
    .await
    .expect("broadcast");
    let result = broadcast::process_chunk("123456:fake-token", created.id, 100)
        .await
        .expect("chunk");
    // The delivery still lands — formatting never costs a delivery.
    assert_eq!(result.processed, 1);
    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.sent_count, 1);

    let sent = FORMAT_SENT.lock().expect("lock");
    let mine: Vec<_> = sent.iter().filter(|p| p["chat_id"] == json!(333)).collect();
    assert_eq!(mine.len(), 2, "formatted attempt + plain fallback");
    assert_eq!(mine[0]["parse_mode"], json!("MarkdownV2"));
    assert!(mine[1].get("parse_mode").is_none());
    assert_eq!(mine[1]["text"], json!("**Hello** everyone"));
}

#[laravel::test]
async fn broadcast_detail_preview_props_carry_rendered_html(app: Application) {
    let admin = make_user("fmt-admin@telegram.local", true).await;
    let created = broadcast::create_broadcast(
        Some(admin.id as i64),
        0,
        "**Hello** world",
        Broadcast::STATUS_DRAFT,
        None,
    )
    .await
    .expect("broadcast");

    app.get(format!("/admin/broadcast/{}/", created.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/BroadcastShow")
        .equals("broadcast.text_html", "<strong>Hello</strong> world");
}

// ── Audit B-H5: delivery claiming ────────────────────────────────────

#[laravel::test]
async fn claim_for_sending_only_lets_one_caller_win(_app: Application) {
    let user = make_user("claim@telegram.local", true).await;
    let created = broadcast::create_broadcast(Some(user.id as i64), 0, "once only", Broadcast::STATUS_DRAFT, None)
        .await
        .expect("broadcast");

    assert!(broadcast::claim_for_sending(created.id).await.expect("first claim"));
    // A second send request (double-click, duplicate callback) is a
    // no-op: it must not dispatch the job again.
    assert!(!broadcast::claim_for_sending(created.id).await.expect("second claim"));
    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.status, Broadcast::STATUS_QUEUED);
}

#[laravel::test]
async fn double_send_request_leaves_the_broadcast_untouched(app: Application) {
    let _http = client::fake();
    let admin = make_user("dbl-admin@telegram.local", true).await;
    let fan = make_user("dbl-fan@telegram.local", false).await;
    make_profile(&fan, 888, false, false).await;
    let created = broadcast::create_broadcast(Some(admin.id as i64), 0, "send me once", Broadcast::STATUS_DRAFT, None)
        .await
        .expect("broadcast");

    app.post(format!("/admin/broadcast/{}/send/", created.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    let after_first = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after_first.status, Broadcast::STATUS_COMPLETED);
    assert_eq!(
        after_first.sent_count + after_first.failed_count + after_first.blocked_count,
        1
    );

    // The second send POST is a no-op: no new dispatch, no counter or
    // status change, still exactly one delivery row.
    app.post(format!("/admin/broadcast/{}/send/", created.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    let after_second = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after_second.status, Broadcast::STATUS_COMPLETED);
    assert_eq!(
        after_second.sent_count + after_second.failed_count + after_second.blocked_count,
        1
    );
    assert_eq!(BroadcastDelivery::query().count().await.expect("count"), 1);
}

/// Chat ids captured by the overlap test's Telegram fake.
static OVERLAP_SENT: std::sync::Mutex<Vec<i64>> = std::sync::Mutex::new(Vec::new());

#[laravel::test]
async fn overlapping_chunks_deliver_each_message_exactly_once(_app: Application) {
    let user = make_user("overlap@telegram.local", false).await;
    for i in 0..10i64 {
        make_profile(&user, 50_000 + i, false, false).await;
    }
    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
        if let Some(chat_id) = request.data()["chat_id"].as_i64() {
            OVERLAP_SENT.lock().expect("lock").push(chat_id);
        }
        client::response().json(json!({ "ok": true, "result": {} }))
    });

    let created = broadcast::create_broadcast(Some(user.id as i64), 0, "overlap", Broadcast::STATUS_QUEUED, None)
        .await
        .expect("broadcast");
    // Two chunk runs racing (double dispatch / job retry overlap):
    // the claiming update must partition the deliveries so each user
    // is sent exactly one message.
    let (first, second) = tokio::join!(
        broadcast::process_chunk("123456:fake-token", created.id, 250),
        broadcast::process_chunk("123456:fake-token", created.id, 250),
    );
    let first = first.expect("chunk one");
    let second = second.expect("chunk two");
    assert_eq!(first.processed + second.processed, 10);

    let mine: Vec<i64> = {
        let sent = OVERLAP_SENT.lock().expect("lock");
        sent.iter()
            .copied()
            .filter(|id| (50_000..50_010).contains(id))
            .collect()
    };
    assert_eq!(mine.len(), 10, "each delivery sent exactly once: {mine:?}");
    let mut unique = mine.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 10, "no duplicate sends: {mine:?}");

    let still_queued = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(created.id))
        .filter(BroadcastDelivery::status.eq(BroadcastDelivery::STATUS_QUEUED.to_string()))
        .count()
        .await
        .expect("count");
    assert_eq!(still_queued, 0);
}

#[laravel::test]
async fn stale_sending_claim_is_reclaimed_and_sent(_app: Application) {
    use laravel::time::ToSpan;

    let user = make_user("stale@telegram.local", false).await;
    make_profile(&user, 111, false, false).await;
    make_profile(&user, 222, false, false).await;
    let http = client::fake().with("api.telegram.org/*", json!({ "ok": true, "result": {} }));

    let created = broadcast::create_broadcast(
        Some(user.id as i64),
        0,
        "crash recovery",
        Broadcast::STATUS_QUEUED,
        None,
    )
    .await
    .expect("broadcast");
    // Simulate a crashed chunk: it claimed the first delivery over
    // ten minutes ago and never wrote an outcome.
    let first = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(created.id))
        .order_by(BroadcastDelivery::id.asc())
        .first()
        .await
        .expect("query")
        .expect("delivery");
    let stale: laravel::time::Timestamp = (laravel::now() - 11.minutes()).into();
    update!(BroadcastDelivery::query().filter(BroadcastDelivery::id.eq(first.id)) {
        status: "sending".to_string(),
        updated_at: stale,
    })
    .await
    .expect("age the claim");

    let result = broadcast::process_chunk("123456:fake-token", created.id, 100)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 2);
    http.assert_sent_count(2);
    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.status, Broadcast::STATUS_COMPLETED);
    assert_eq!(after.sent_count, 2);
}

#[laravel::test]
async fn fresh_sending_claim_is_not_stolen(_app: Application) {
    let user = make_user("fresh-claim@telegram.local", false).await;
    make_profile(&user, 111, false, false).await;
    make_profile(&user, 222, false, false).await;
    let http = client::fake().with("api.telegram.org/*", json!({ "ok": true, "result": {} }));

    let created = broadcast::create_broadcast(Some(user.id as i64), 0, "live claim", Broadcast::STATUS_QUEUED, None)
        .await
        .expect("broadcast");
    // A live chunk owns the first delivery right now: this run must
    // deliver only the queued one and leave the broadcast unfinished.
    let first = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(created.id))
        .order_by(BroadcastDelivery::id.asc())
        .first()
        .await
        .expect("query")
        .expect("delivery");
    let now: laravel::time::Timestamp = laravel::now().into();
    update!(BroadcastDelivery::query().filter(BroadcastDelivery::id.eq(first.id)) {
        status: "sending".to_string(),
        updated_at: now,
    })
    .await
    .expect("claim");

    let result = broadcast::process_chunk("123456:fake-token", created.id, 100)
        .await
        .expect("chunk");
    assert_eq!(result.processed, 1);
    assert!(result.remaining, "a live claim keeps the broadcast unfinished");
    http.assert_sent_count(1);
    let claimed = BroadcastDelivery::find(first.id)
        .await
        .expect("query")
        .expect("delivery");
    assert_eq!(claimed.status, "sending");
    let after = Broadcast::find(created.id).await.expect("query").expect("broadcast");
    assert_eq!(after.status, Broadcast::STATUS_SENDING);
}
