use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;

use metaincomehub_rs::models::{Coin, User};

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

#[laravel::test]
async fn admin_can_upload_a_coin_photo_and_the_card_uses_it(app: Application) {
    let admin = make_user("admin@telegram.local", true).await;
    let coin = make_coin().await;

    app.post(&format!("/admin/coins/{}/image/", coin.id))
        .acting_as(&admin)
        .attach("image", Attachment::fake_image("coin.png", 96, 96))
        .await
        .assert_redirect_to("/admin/coins/");

    // The stored photo is exposed as a /storage/ URL for the card icon slot.
    let response = app
        .get(&format!("/admin/coins/{}/json/", coin.id))
        .acting_as(&admin)
        .await
        .assert_ok();
    let image_url = response.json()["image_url"].as_str().expect("image url").to_string();
    assert!(
        image_url.starts_with("/storage/coins/"),
        "unexpected image url: {image_url}"
    );

    // And it is actually served from the public disk mount.
    let stored = Coin::find(coin.id).await.expect("coin query").expect("coin");
    let path = stored.image_path.expect("image path stored");
    app.get(&format!("/storage/{path}")).await.assert_ok();
}

#[laravel::test]
async fn non_image_uploads_are_rejected(app: Application) {
    let admin = make_user("admin2@telegram.local", true).await;
    let coin = make_coin().await;

    app.post(&format!("/admin/coins/{}/image/", coin.id))
        .acting_as(&admin)
        .attach("image", Attachment::fake("notes.txt", 120))
        .await
        .assert_redirect_to("/admin/coins/");

    let stored = Coin::find(coin.id).await.expect("coin query").expect("coin");
    assert!(
        stored.image_path.is_none(),
        "text file must not be stored as a coin photo"
    );
}

#[laravel::test]
async fn coin_without_photo_has_no_image_url(app: Application) {
    let admin = make_user("admin3@telegram.local", true).await;
    let coin = make_coin().await;

    let response = app
        .get(&format!("/admin/coins/{}/json/", coin.id))
        .acting_as(&admin)
        .await
        .assert_ok();
    assert_eq!(response.json()["image_url"], serde_json::Value::Null);
}
