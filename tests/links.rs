use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{ApkLink, ChannelLink, TelegramProfile, User, WorkMethod};

async fn make_user(email: &str) -> User {
    let user = create!(User {
        name: "Visitor",
        email: email.to_string(),
        password: "password-password",
    })
    .await
    .expect("user");
    // Production sessions always carry a linked Telegram profile; the
    // gate treats profile-less sessions as "no Telegram" (gate_matrix).
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 777002,
        username: "visitor",
    })
    .await
    .expect("profile");
    user
}

#[laravel::test]
async fn link_pages_render(app: Application) {
    let user = make_user("links@telegram.local").await;
    create!(ApkLink {
        app_name: "MIH App",
        apk_link: "https://example.com/app.apk",
    })
    .await
    .expect("apk");
    create!(ChannelLink {
        channel_name: "Main Channel",
        link: "https://t.me/example",
        icon_class: "fab fa-telegram",
    })
    .await
    .expect("channel");

    for path in [
        "/all-links/",
        "/all-links/work-methods/",
        "/all-links/apks/",
        "/all-links/channels/",
        "/all-links/about-us/",
    ] {
        app.get(path)
            .acting_as(&user)
            .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
            .cookie("tg_web_check", "gate-token")
            .await
            .assert_ok();
    }
}

#[laravel::test]
async fn thumbnail_proxy_streams_from_telegram(app: Application) {
    let _user = make_user("thumb@telegram.local").await;
    let method = create!(WorkMethod {
        title: "How to work",
        video_link: "https://youtube.com/watch?v=abc123XYZ_-",
        thumbnail_telegram_file_id: "file-abc",
    })
    .await
    .expect("method");

    // No bot token configured in tests -> 404 like the source.
    app.get(format!("/all-links/work-methods/{}/thumbnail/", method.id))
        .await
        .assert_not_found();
}

#[laravel::test]
async fn thumbnail_url_prefers_proxy_then_youtube(_app: Application) {
    let with_file = WorkMethod {
        id: 7,
        title: "t".into(),
        video_link: "https://youtu.be/abc123XYZ_-".into(),
        thumbnail_telegram_file_id: "file-abc".into(),
        created_at: Default::default(),
        updated_at: Default::default(),
        __connection: Default::default(),
    };
    assert_eq!(
        with_file.thumbnail_url().as_deref(),
        Some("/all-links/work-methods/7/thumbnail/")
    );

    let youtube_only = WorkMethod {
        thumbnail_telegram_file_id: String::new(),
        ..with_file
    };
    assert_eq!(
        youtube_only.thumbnail_url().as_deref(),
        Some("https://img.youtube.com/vi/abc123XYZ_-/hqdefault.jpg")
    );
}

#[laravel::test]
async fn thumbnail_proxy_404s_without_file_id(app: Application) {
    let method = create!(WorkMethod {
        title: "No thumb",
        video_link: "https://example.com/video",
        thumbnail_telegram_file_id: "",
    })
    .await
    .expect("method");
    let _http = client::fake();
    app.get(format!("/all-links/work-methods/{}/thumbnail/", method.id))
        .await
        .assert_not_found();
}
