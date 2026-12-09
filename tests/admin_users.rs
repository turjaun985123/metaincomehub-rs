//! Admin Users search (user order 2026-12-09: "user section e user
//! search option nai"): server-side `?q=` over name, Telegram username,
//! telegram_id and the linked account's email, with pagination that
//! preserves the query.

use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{TelegramProfile, User};

async fn make_user(email: &str, name: &str, is_admin: bool) -> User {
    create!(User {
        name: name.to_string(),
        email: email.to_string(),
        password: "password-password",
        is_admin,
    })
    .await
    .expect("user")
}

async fn make_profile(user: &User, telegram_id: i64, username: &str, first_name: &str) -> TelegramProfile {
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id,
        username: username.to_string(),
        first_name: first_name.to_string(),
    })
    .await
    .expect("profile")
}

#[laravel::test]
async fn users_page_requires_admin(app: Application) {
    let plain = make_user("plain@telegram.local", "Plain", false).await;
    app.get("/admin/users/").acting_as(&plain).await.assert_forbidden();
}

#[laravel::test]
async fn search_matches_username_name_telegram_id_and_email(app: Application) {
    let admin = make_user("users-admin@telegram.local", "Admin", true).await;
    let alice = make_user("alice@example.com", "Alice A", false).await;
    make_profile(&alice, 111222, "alice_tg", "Alice").await;
    let bob = make_user("bob@example.com", "Bob B", false).await;
    make_profile(&bob, 333444, "bob_tg", "Bob").await;

    // Telegram username fragment, case-insensitive.
    app.get("/admin/users/?q=ALICE_T")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Users")
        .equals("total", 1)
        .equals("profiles.0.username", "alice_tg")
        .equals("q", "ALICE_T");

    // First-name fragment.
    app.get("/admin/users/?q=bob")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Users")
        .equals("total", 1)
        .equals("profiles.0.telegram_id", 333444);

    // Telegram ID fragment.
    app.get("/admin/users/?q=1112")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Users")
        .equals("total", 1)
        .equals("profiles.0.username", "alice_tg");

    // Linked account email fragment.
    app.get("/admin/users/?q=bob@exa")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Users")
        .equals("total", 1)
        .equals("profiles.0.username", "bob_tg");

    // Nothing matches: the empty state is driven by total = 0 + the
    // echoed query.
    app.get("/admin/users/?q=zzz-no-match")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Users")
        .equals("total", 0)
        .has_count("profiles", 0)
        .equals("q", "zzz-no-match");
}

#[laravel::test]
async fn search_pagination_preserves_the_query(app: Application) {
    let admin = make_user("users-admin2@telegram.local", "Admin", true).await;
    let owner = make_user("many@example.com", "Many", false).await;
    for i in 0..21i64 {
        make_profile(&owner, 500_000 + i, &format!("matchuser{i}"), "Match").await;
    }
    make_profile(&owner, 999_999, "someoneelse", "Other").await;

    // 21 matches at 20 per page: page 1 is full, total/pages reflect the
    // filtered set (the non-matching profile is excluded).
    app.get("/admin/users/?q=matchuser")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Users")
        .equals("total", 21)
        .equals("pages", 2)
        .equals("page", 1)
        .has_count("profiles", 20);

    // Page 2 keeps the query and returns the remaining match.
    app.get("/admin/users/?q=matchuser&page=2")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Users")
        .equals("total", 21)
        .equals("page", 2)
        .equals("q", "matchuser")
        .has_count("profiles", 1);
}

#[laravel::test]
async fn search_spans_pages_and_page_counts_are_grouped(app: Application) {
    // Audit P-H2: search + pagination run in SQL and the per-page
    // order/submission counts come from grouped queries — page 2 of
    // a >20-result search still returns the right slice and counts.
    let admin = make_user("users-admin3@telegram.local", "Admin", true).await;
    let owner = make_user("crowd@example.com", "Crowd", false).await;
    for i in 0..25i64 {
        make_profile(&owner, 700_000 + i, &format!("seekme{i}"), "Seek").await;
    }
    let coin = create!(app::models::Coin {
        name: "CountCoin",
        description: "",
        is_active: true,
        order: 1,
    })
    .await
    .expect("coin");
    for i in 0..2 {
        create!(app::models::Order {
            order_id: format!("MIH-CNT{i}"),
            coin_id: coin.id,
            telegram_username: "@crowd".to_string(),
            user_id: Some(owner.id as i64),
            coin_amount: "5000".parse::<laravel::numeric::Decimal>().expect("decimal"),
            total_amount: "250.00".parse::<laravel::numeric::Decimal>().expect("decimal"),
            status: "pending".to_string(),
        })
        .await
        .expect("order");
    }

    app.get("/admin/users/?q=seekme")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Users")
        .equals("total", 25)
        .equals("pages", 2)
        .has_count("profiles", 20)
        .equals("profiles.0.order_count", 2)
        .equals("profiles.0.submission_count", 0);

    app.get("/admin/users/?q=seekme&page=2")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Users")
        .equals("total", 25)
        .equals("page", 2)
        .has_count("profiles", 5);
}
