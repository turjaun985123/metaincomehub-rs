//! Admin Analytics (user order 2026-12-09): headline aggregates and
//! 14-day activity, computed from the live tables on every request —
//! no stored counters and no invented metrics. Day boundaries are
//! Asia/Dhaka (the app's timezone), applied by converting each stored
//! UTC timestamp into that zone before bucketing.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use serde::Serialize;
use serde_json::json;

use crate::models::{Broadcast, Coin, Order, Submission, TelegramProfile, User};

fn require_admin(user: &Authenticated<User>) -> laravel::Result<()> {
    if user.is_admin {
        Ok(())
    } else {
        Err(laravel::abort(403))
    }
}

const DAY_COUNT: i64 = 14;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Serialize)]
struct DayOrders {
    /// ISO date (Asia/Dhaka), e.g. "2026-12-09".
    date: String,
    /// Short label for the chart axis, e.g. "Dec 9".
    label: String,
    count: i64,
    approved_amount: String,
}

#[derive(Serialize)]
struct DaySubmissions {
    date: String,
    label: String,
    count: i64,
    oks: i64,
}

#[derive(Serialize)]
struct CoinStat {
    name: String,
    orders: i64,
    approved_amount: String,
}

fn day_label(date: Date) -> String {
    format!("{} {}", MONTHS[(date.month() - 1) as usize], date.day())
}

/// The last `DAY_COUNT` Asia/Dhaka calendar days, oldest first,
/// ending today.
fn last_days(tz: &TimeZone) -> Vec<Date> {
    let today = laravel::now().timestamp().to_zoned_datetime(tz.clone()).date();
    let start = today.checked_sub((DAY_COUNT - 1).days()).unwrap_or(today);
    let mut days = Vec::with_capacity(DAY_COUNT as usize);
    let mut day = start;
    for _ in 0..DAY_COUNT {
        days.push(day);
        day = day.tomorrow().unwrap_or(day);
    }
    days
}

pub async fn analytics(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let tz = TimeZone::get("Asia/Dhaka").expect("IANA timezone database");
    let days = last_days(&tz);
    let bucket_of = |date: Date| days.iter().position(|day| *day == date);

    // ── Orders: totals, status split, per-day and per-coin ──────
    let orders = Order::query().get().await?;
    let mut orders_pending = 0i64;
    let mut orders_approved = 0i64;
    let mut orders_cancelled = 0i64;
    let mut approved_revenue = Decimal::default();
    let mut day_counts = vec![0i64; DAY_COUNT as usize];
    let mut day_approved = vec![Decimal::default(); DAY_COUNT as usize];
    // coin_id → (orders, approved sum)
    let mut per_coin: std::collections::HashMap<i64, (i64, Decimal)> = std::collections::HashMap::new();
    for order in &orders {
        let approved = order.status == Order::STATUS_APPROVED;
        if approved {
            orders_approved += 1;
        } else if order.status == Order::STATUS_CANCELLED {
            orders_cancelled += 1;
        } else {
            orders_pending += 1;
        }
        let entry = per_coin.entry(order.coin_id).or_default();
        entry.0 += 1;
        if approved {
            approved_revenue += order.total_amount.clone();
            entry.1 += order.total_amount.clone();
        }
        let date = order.created_at.to_zoned_datetime(tz.clone()).date();
        if let Some(bucket) = bucket_of(date) {
            day_counts[bucket] += 1;
            if approved {
                day_approved[bucket] += order.total_amount.clone();
            }
        }
    }
    let orders_by_day: Vec<DayOrders> = days
        .iter()
        .enumerate()
        .map(|(i, day)| DayOrders {
            date: day.to_string(),
            label: day_label(*day),
            count: day_counts[i],
            approved_amount: day_approved[i].normalized().to_string(),
        })
        .collect();

    let coins = Coin::query().order_by(Coin::order.asc()).get().await?;
    let mut coin_stats: Vec<(usize, CoinStat)> = coins
        .iter()
        .enumerate()
        .map(|(position, coin)| {
            let (count, sum) = per_coin.get(&coin.id).cloned().unwrap_or_default();
            (
                position,
                CoinStat {
                    name: coin.name.clone(),
                    orders: count,
                    approved_amount: sum.normalized().to_string(),
                },
            )
        })
        .collect();
    // Busiest coins first; the admin `order` breaks ties so the
    // table is stable between requests.
    coin_stats.sort_by(|a, b| b.1.orders.cmp(&a.1.orders).then(a.0.cmp(&b.0)));
    let coin_stats: Vec<CoinStat> = coin_stats.into_iter().map(|(_, stat)| stat).collect();

    // ── Instagram submissions: total OKs + per-day ───────────────
    let submissions = Submission::query().get().await?;
    let mut total_oks = 0i64;
    let mut sub_counts = vec![0i64; DAY_COUNT as usize];
    let mut sub_oks = vec![0i64; DAY_COUNT as usize];
    for submission in &submissions {
        total_oks += submission.ok_count;
        let date = submission.submitted_at.to_zoned_datetime(tz.clone()).date();
        if let Some(bucket) = bucket_of(date) {
            sub_counts[bucket] += 1;
            sub_oks[bucket] += submission.ok_count;
        }
    }
    let submissions_by_day: Vec<DaySubmissions> = days
        .iter()
        .enumerate()
        .map(|(i, day)| DaySubmissions {
            date: day.to_string(),
            label: day_label(*day),
            count: sub_counts[i],
            oks: sub_oks[i],
        })
        .collect();

    // ── Headline counters ────────────────────────────────────────
    // Money strings are normalized before display: the two database
    // drivers return different Decimal scales for the same value
    // (SQLite "400", PostgreSQL "400.000000"), and the page should
    // show one canonical form.
    let broadcasts_sent: i64 = Broadcast::query().get().await?.iter().map(|b| b.sent_count).sum();
    let stats = json!({
        "total_orders": orders.len() as i64,
        "approved_revenue": approved_revenue.normalized().to_string(),
        "total_users": TelegramProfile::query().count().await?,
        "broadcasts_sent": broadcasts_sent,
        "total_oks": total_oks,
        "total_coins": coins.len() as i64,
        "orders_pending": orders_pending,
        "orders_approved": orders_approved,
        "orders_cancelled": orders_cancelled,
    });

    Ok(inertia::render(
        "Admin/Analytics",
        props! { stats, orders_by_day, submissions_by_day, coin_stats },
    ))
}
