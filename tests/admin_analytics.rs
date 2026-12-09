//! Admin Analytics + Security sections (user order 2026-12-09):
//! Analytics aggregates are computed from the live tables with
//! Asia/Dhaka day boundaries; the password-recovery card moved off
//! the Dashboard into /admin/security/ (its save flow is covered in
//! admin_forgot.rs).

use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use app::models::{Broadcast, Coin, Order, Submission, SubmissionSession, TelegramProfile, User};

async fn make_user(email: &str, is_admin: bool) -> User {
    create!(User {
        name: "Person",
        email: email.to_string(),
        password: "analytics-test-pass",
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

async fn make_order(coin: &Coin, order_id: &str, status: &str, total: &str) -> Order {
    create!(Order {
        order_id: order_id.to_string(),
        coin_id: coin.id,
        telegram_username: "@buyer",
        coin_amount: 5000,
        total_amount: total.parse::<laravel::numeric::Decimal>().expect("decimal"),
        status: status.to_string(),
    })
    .await
    .expect("order")
}

fn at(iso: &str) -> Timestamp {
    iso.parse::<Timestamp>().expect("timestamp")
}

#[laravel::test]
async fn analytics_requires_admin(app: Application) {
    let plain = make_user("ana-plain@telegram.local", false).await;
    app.get("/admin/analytics/").acting_as(&plain).await.assert_forbidden();
    let admin = make_user("ana-admin@telegram.local", true).await;
    app.get("/admin/analytics/").acting_as(&admin).await.assert_ok();
}

#[laravel::test]
async fn analytics_renders_on_an_empty_database(app: Application) {
    let admin = make_user("ana-empty@telegram.local", true).await;
    app.get("/admin/analytics/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Analytics")
        .equals("stats.total_orders", 0)
        .equals("stats.total_users", 0)
        .equals("stats.total_oks", 0)
        .equals("stats.approved_revenue", "0")
        .equals("orders_by_day.13.count", 0)
        .equals("submissions_by_day.13.count", 0);
}

#[laravel::test]
async fn analytics_aggregates_orders_submissions_and_counters(app: Application) {
    let admin = make_user("ana-full@telegram.local", true).await;
    let coin_a = make_coin("CoinA", 1).await;
    let coin_b = make_coin("CoinB", 2).await;

    // Two Telegram profiles (the "total users" headline).
    for (i, tg) in [700001i64, 700002].iter().enumerate() {
        create!(TelegramProfile {
            user_id: admin.id as i64,
            telegram_id: *tg,
            username: format!("user{i}"),
        })
        .await
        .expect("profile");
    }

    // Broadcast counters feed the "messages sent" headline.
    create!(Broadcast {
        text: "hello",
        sent_count: 7,
    })
    .await
    .expect("broadcast");

    // Seed orders on two distinct Asia/Dhaka days by travelling the
    // app clock: 10:00 UTC is 16:00 in Dhaka, safely inside the day.
    app.travel_to(at("2026-12-07T10:00:00Z"));
    make_order(&coin_a, "MIH-ANA-OLD1", "approved", "250.00").await;
    make_order(&coin_a, "MIH-ANA-OLD2", "pending", "90.00").await;

    app.travel_to(at("2026-12-09T10:00:00Z"));
    make_order(&coin_a, "MIH-ANA-NEW1", "approved", "100.00").await;
    make_order(&coin_b, "MIH-ANA-NEW2", "approved", "50.00").await;
    make_order(&coin_b, "MIH-ANA-NEW3", "cancelled", "75.00").await;

    // Instagram submissions on the same two Dhaka days.
    let session = create!(SubmissionSession {
        title: "Daily",
        open_time: laravel::time::civil::Time::new(0, 0, 0, 0).expect("open"),
        close_time: laravel::time::civil::Time::new(23, 59, 0, 0).expect("close"),
        is_active: true,
    })
    .await
    .expect("session");
    create!(Submission {
        session_id: session.id,
        target_date: laravel::time::civil::Date::new(2026, 12, 7).expect("date"),
        telegram_username: "@worker",
        id_count: 10,
        ok_count: 3,
        submitted_at: at("2026-12-07T10:05:00Z"),
    })
    .await
    .expect("submission old");
    create!(Submission {
        session_id: session.id,
        target_date: laravel::time::civil::Date::new(2026, 12, 9).expect("date"),
        telegram_username: "@worker",
        id_count: 12,
        ok_count: 5,
        submitted_at: at("2026-12-09T10:05:00Z"),
    })
    .await
    .expect("submission new");

    let response = app.get("/admin/analytics/").acting_as(&admin).await;
    response
        .assert_ok()
        .assert_inertia()
        .component("Admin/Analytics")
        // Headline counters.
        .equals("stats.total_orders", 5)
        .equals("stats.approved_revenue", "400.00")
        .equals("stats.total_users", 2)
        .equals("stats.broadcasts_sent", 7)
        .equals("stats.total_oks", 8)
        .equals("stats.total_coins", 2)
        // Status split.
        .equals("stats.orders_pending", 1)
        .equals("stats.orders_approved", 3)
        .equals("stats.orders_cancelled", 1)
        // 14 Dhaka days, Nov 26 .. Dec 9; today is the last bucket.
        .equals("orders_by_day.0.date", "2026-11-26")
        .equals("orders_by_day.13.date", "2026-12-09")
        .equals("orders_by_day.11.count", 2)
        .equals("orders_by_day.11.approved_amount", "250.00")
        .equals("orders_by_day.13.count", 3)
        .equals("orders_by_day.13.approved_amount", "150.00")
        .equals("orders_by_day.12.count", 0)
        // Instagram buckets mirror the same days.
        .equals("submissions_by_day.11.count", 1)
        .equals("submissions_by_day.11.oks", 3)
        .equals("submissions_by_day.13.count", 1)
        .equals("submissions_by_day.13.oks", 5)
        // Per-coin: busiest first.
        .equals("coin_stats.0.name", "CoinA")
        .equals("coin_stats.0.orders", 3)
        .equals("coin_stats.0.approved_amount", "350.00")
        .equals("coin_stats.1.name", "CoinB")
        .equals("coin_stats.1.orders", 2)
        .equals("coin_stats.1.approved_amount", "50.00");
}
