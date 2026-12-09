use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{GlobalPaymentMethod, TelegramProfile, User, UserPaymentMethod};

async fn make_user(email: &str) -> User {
    let user = create!(User {
        name: "Payer",
        email: email.to_string(),
        password: "password-password",
    })
    .await
    .expect("user");
    // Production sessions always carry a linked Telegram profile; the
    // gate treats profile-less sessions as "no Telegram" (gate_matrix).
    // telegram_id just needs to be unique per test user: derive it from
    // the email bytes.
    let telegram_id: i64 = (email
        .bytes()
        .fold(880_000i64, |acc, b| acc.wrapping_mul(31).wrapping_add(i64::from(b)))
        .unsigned_abs()
        % 900_000_000) as i64
        + 10_000;
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id,
        username: "payer",
    })
    .await
    .expect("profile");
    user
}

async fn make_global(name: &str) -> GlobalPaymentMethod {
    create!(GlobalPaymentMethod {
        name: name.to_string(),
        description: "",
        is_active: true,
    })
    .await
    .expect("global")
}

#[laravel::test]
async fn save_list_and_delete_method(app: Application) {
    let user = make_user("pay1@telegram.local").await;
    let global = make_global("bKash").await;

    // Empty account number -> exact source error.
    app.post("/payments/api/methods/save/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .json(json!({ "global_method_id": global.id, "account_number": "  " }))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "Account number is required" }));

    // Save, then update the same (user, global) pair.
    app.post("/payments/api/methods/save/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .json(json!({ "global_method_id": global.id, "account_number": "01711111111" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "created": true, "display_name": "bKash" }));
    app.post("/payments/api/methods/save/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .json(json!({ "global_method_id": global.id, "account_number": "01722222222" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "created": false }));

    app.get("/payments/api/methods/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok()
        .assert_json(json!({
            "methods": [{ "id": global.id, "user_account_number": "01722222222", "is_saved_and_active": true }],
        }));

    let saved = UserPaymentMethod::query().first().await.expect("query").expect("saved");
    app.post(format!("/payments/api/methods/{}/delete/", saved.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));
    assert_eq!(UserPaymentMethod::query().count().await.expect("count"), 0);
}

#[laravel::test]
async fn batch_save_groups_and_batch_delete(app: Application) {
    let user = make_user("pay2@telegram.local").await;
    let bkash = make_global("bKash").await;
    let nagad = make_global("Nagad").await;
    let rocket = make_global("Rocket").await;

    app.post("/payments/api/methods/batch-save/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .json(json!({ "account_number": "01733333333", "global_method_ids": [bkash.id, nagad.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));

    app.get("/payments/api/methods/list-grouped/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok()
        .assert_json(json!({
            "grouped": [{ "account_number": "01733333333", "global_method_ids": [bkash.id, nagad.id] }],
        }));

    // Re-saving the same number with fewer methods unchecks the rest.
    app.post("/payments/api/methods/batch-save/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .json(json!({ "account_number": "01733333333", "global_method_ids": [rocket.id] }))
        .await
        .assert_ok();
    assert_eq!(UserPaymentMethod::query().count().await.expect("count"), 1);

    // Renaming a number via old_account_number moves the group.
    app.post("/payments/api/methods/batch-save/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .json(json!({
            "account_number": "01744444444",
            "global_method_ids": [rocket.id],
            "old_account_number": "01733333333",
        }))
        .await
        .assert_ok();
    app.get("/payments/api/methods/list-grouped/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok()
        .assert_json(json!({
            "grouped": [{ "account_number": "01744444444", "global_method_ids": [rocket.id] }],
        }));

    app.post("/payments/api/methods/batch-delete/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .json(json!({ "account_number": "01744444444" }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "deleted": 1 }));
    assert_eq!(UserPaymentMethod::query().count().await.expect("count"), 0);
}

#[laravel::test]
async fn batch_save_validates_input(app: Application) {
    let user = make_user("pay3@telegram.local").await;
    app.post("/payments/api/methods/batch-save/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .json(json!({ "account_number": "", "global_method_ids": [] }))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "Account number is required" }));
    app.post("/payments/api/methods/batch-save/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .json(json!({ "account_number": "017", "global_method_ids": "nope" }))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "global_method_ids must be a list" }));
}

#[laravel::test]
async fn settings_page_renders(app: Application) {
    let user = make_user("pay4@telegram.local").await;
    app.get("/payments/settings/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok();
}
