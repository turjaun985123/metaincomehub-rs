use laravel::http::client::{self, Attachment, Request};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{Coin, User};

/// Coin photos are sent by the bot to Telegram Group 1 (user order
/// 2026-12-09), so these tests boot the app with a fake bot token and
/// group id configured.
fn app_with_telegram() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .with_env("TELEGRAM_GROUP_CHAT_ID", "-1001234567890")
        .create()
}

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

async fn make_coin() -> Coin {
    create!(Coin {
        name: "PhotoCoin",
        description: "",
        is_active: true,
        order: 1,
    })
    .await
    .expect("coin")
}

#[laravel::test]
async fn admin_pages_reject_non_admins(app: Application) {
    let user = make_user("plain@telegram.local", false).await;
    app.get("/admin/coins/").acting_as(&user).await.assert_forbidden();
}

#[laravel::test(app = app_with_telegram)]
async fn upload_sends_photo_to_group_1_and_saves_largest_file_id(app: Application) {
    let http = client::fake().with("api.telegram.org/*", |request: &Request| {
        if request.url().contains("sendPhoto") {
            client::response().json(json!({
                "ok": true,
                "result": { "message_id": 42, "photo": [
                    { "file_id": "SMALL_FILE_ID", "width": 90, "height": 90 },
                    { "file_id": "LARGE_FILE_ID", "width": 800, "height": 800 }
                ] }
            }))
        } else {
            client::response().json(json!({ "ok": true, "result": {} }))
        }
    });
    let admin = make_user("admin@telegram.local", true).await;
    let coin = make_coin().await;

    app.post(format!("/admin/coins/{}/image/", coin.id))
        .acting_as(&admin)
        .attach("image", Attachment::fake_image("coin.png", 96, 96))
        .await
        .assert_redirect_to("/admin/coins/");

    // Exactly one Telegram call: sendPhoto to Group 1 with the image.
    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.url().contains("sendPhoto")
            && request.data()["chat_id"] == json!("-1001234567890")
            && request.has_file("photo", "coin.png")
    });

    // Only the largest size's file_id is stored — nothing on local disk.
    let stored = Coin::find(coin.id).await.expect("coin query").expect("coin");
    assert_eq!(stored.image_file_id.as_deref(), Some("LARGE_FILE_ID"));
    assert!(stored.image_path.is_none(), "coin photos no longer live on local disk");

    // The card URL is the token-hiding media proxy.
    let response = app
        .get(format!("/admin/coins/{}/json/", coin.id))
        .acting_as(&admin)
        .await;
    response.assert_ok();
    assert_eq!(
        response.json()["image_url"],
        json!(format!("/media/coins/{}", coin.id))
    );
}

#[laravel::test(app = app_with_telegram)]
async fn telegram_failure_keeps_previous_photo_state(app: Application) {
    let _http = client::fake().with(
        "api.telegram.org/*",
        client::response().status(403).json(json!({
            "ok": false, "error_code": 403,
            "description": "Forbidden: bot is not a member of the chat",
        })),
    );
    let admin = make_user("admin-fail@telegram.local", true).await;
    let coin = create!(Coin {
        name: "FailCoin",
        description: "",
        is_active: true,
        order: 1,
        image_file_id: Some("OLD_FILE_ID".to_string()),
    })
    .await
    .expect("coin");

    app.post(format!("/admin/coins/{}/image/", coin.id))
        .acting_as(&admin)
        .attach("image", Attachment::fake_image("coin.png", 96, 96))
        .await
        .assert_redirect_to("/admin/coins/");

    let stored = Coin::find(coin.id).await.expect("coin query").expect("coin");
    assert_eq!(stored.image_file_id.as_deref(), Some("OLD_FILE_ID"));
    assert!(stored.image_path.is_none());
}

#[laravel::test(app = app_with_telegram)]
async fn media_route_streams_photo_bytes_for_file_id_coin(app: Application) {
    let _http = client::fake().with("api.telegram.org/*", |request: &Request| {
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
        name: "StreamCoin",
        description: "",
        is_active: true,
        order: 1,
        image_file_id: Some("LARGE_FILE_ID".to_string()),
    })
    .await
    .expect("coin");

    // Public (img tags): no login, bytes streamed, token never exposed.
    app.get(format!("/media/coins/{}", coin.id))
        .await
        .assert_ok()
        .assert_header("content-type", "image/jpeg")
        .assert_see("FAKE-JPEG-BYTES");
}

#[laravel::test]
async fn remove_clears_file_id_and_legacy_path(app: Application) {
    let admin = make_user("admin-rm@telegram.local", true).await;
    let coin = create!(Coin {
        name: "RemoveCoin",
        description: "",
        is_active: true,
        order: 1,
        image_file_id: Some("SOME_FILE_ID".to_string()),
        image_path: Some("coins/legacy.jpg".to_string()),
    })
    .await
    .expect("coin");

    app.post(format!("/admin/coins/{}/image/remove/", coin.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/coins/");

    let stored = Coin::find(coin.id).await.expect("coin query").expect("coin");
    assert!(stored.image_file_id.is_none());
    assert!(stored.image_path.is_none());

    let response = app
        .get(format!("/admin/coins/{}/json/", coin.id))
        .acting_as(&admin)
        .await;
    response.assert_ok();
    assert_eq!(response.json()["image_url"], serde_json::Value::Null);
}

#[laravel::test]
async fn legacy_local_photo_still_resolves_to_storage_url(app: Application) {
    let admin = make_user("admin-legacy@telegram.local", true).await;
    let coin = create!(Coin {
        name: "LegacyCoin",
        description: "",
        is_active: true,
        order: 1,
        image_path: Some("coins/legacy.jpg".to_string()),
    })
    .await
    .expect("coin");

    let response = app
        .get(format!("/admin/coins/{}/json/", coin.id))
        .acting_as(&admin)
        .await;
    response.assert_ok();
    assert_eq!(
        response.json()["image_url"],
        json!("/storage/coins/legacy.jpg")
    );
}

#[laravel::test]
async fn non_image_uploads_are_rejected(app: Application) {
    let admin = make_user("admin2@telegram.local", true).await;
    let coin = make_coin().await;

    app.post(format!("/admin/coins/{}/image/", coin.id))
        .acting_as(&admin)
        .attach("image", Attachment::fake("notes.txt", 120))
        .await
        .assert_redirect_to("/admin/coins/");

    let stored = Coin::find(coin.id).await.expect("coin query").expect("coin");
    assert!(
        stored.image_file_id.is_none() && stored.image_path.is_none(),
        "text file must not be stored as a coin photo"
    );
}

#[laravel::test]
async fn coin_without_photo_has_no_image_url(app: Application) {
    let admin = make_user("admin3@telegram.local", true).await;
    let coin = make_coin().await;

    let response = app
        .get(format!("/admin/coins/{}/json/", coin.id))
        .acting_as(&admin)
        .await;
    response.assert_ok();
    assert_eq!(response.json()["image_url"], serde_json::Value::Null);
}
