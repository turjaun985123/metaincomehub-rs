//! Admin realtime updates over server-sent events (user order
//! 2026-12-11: "hot reload realtime updates").
//!
//! `GET /admin/events/` streams named events to the signed-in admin:
//! - `orders` — `{pending, latest_order_id}` whenever either changes
//!   (the new-order signal behind the nav badge);
//! - `broadcast` — `{id, status, sent, failed, blocked, total}` for
//!   every queued/sending broadcast whose counters moved, plus one
//!   final event when it leaves the active set;
//! - `ping` — heartbeat so proxies/tunnels keep the stream open.
//!
//! Framework SSE (`laravel::http::sse::EventStream`, docs/responses.md
//! "Event streams") over the existing session cookie — no second
//! server/port/tunnel like Reverb would need on this hosting. The
//! stream sits behind the same admin gate as every panel page and
//! re-checks `is_admin` in the handler; a non-admin gets 403 and no
//! events. Server-side it polls two indexed queries every 2 s, only
//! while an admin is connected, and emits on change only. The stream
//! is bounded (default 300 ticks ≈ 10 min); the browser's EventSource
//! reconnects automatically and the first event after reconnect is a
//! fresh snapshot, so nothing is missed across the seam. Existing
//! endpoints are untouched; pages keep working with the stream down
//! (BroadcastShow falls back to its previous polling).

use laravel::auth::Authenticated;
use laravel::http::sse::{Event, EventStream};
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

use crate::http::handlers::admin_instagram::require_admin;
use crate::models::{Broadcast, Order, User};

/// Poll cadence inside the stream.
const TICK_SECONDS: i64 = 2;
/// Default stream lifetime in ticks (300 × 2 s ≈ 10 min), then the
/// stream closes and EventSource reconnects for a fresh snapshot.
const DEFAULT_MAX_TICKS: u64 = 300;
/// Heartbeat every N ticks (~14 s) when nothing else was sent.
const PING_EVERY_TICKS: u64 = 7;

#[laravel::query]
pub struct EventsQuery {
    /// Bounded-lifetime override (capped at the default). Exists so
    /// tests can read a finite stream; the panel never sends it.
    pub max_ticks: Option<u64>,
}

/// One poll of everything the stream reports. Compared tick to tick
/// so events fire on change only.
#[derive(Clone, PartialEq)]
pub struct AdminSnapshot {
    pub pending_orders: i64,
    pub latest_order_id: Option<i64>,
    pub broadcasts: Vec<BroadcastProgress>,
}

#[derive(Clone, PartialEq)]
pub struct BroadcastProgress {
    pub id: i64,
    pub status: String,
    pub sent: i64,
    pub failed: i64,
    pub blocked: i64,
    pub total: i64,
}

impl BroadcastProgress {
    fn of(broadcast: &Broadcast) -> Self {
        Self {
            id: broadcast.id,
            status: broadcast.status.clone(),
            sent: broadcast.sent_count,
            failed: broadcast.failed_count,
            blocked: broadcast.blocked_count,
            total: broadcast.total_count,
        }
    }

    fn is_active(&self) -> bool {
        self.status == Broadcast::STATUS_QUEUED || self.status == Broadcast::STATUS_SENDING
    }
}

/// Current orders signal + progress for active broadcasts (plus any
/// `watch_ids` that just left the active set, so their final state is
/// emitted once before dropping out).
pub async fn admin_snapshot(watch_ids: &[i64]) -> laravel::Result<AdminSnapshot> {
    let pending_orders = Order::query()
        .filter(Order::status.eq(Order::STATUS_PENDING.to_string()))
        .count()
        .await? as i64;
    let latest_order_id = Order::query()
        .order_by(Order::id.desc())
        .first()
        .await?
        .map(|order| order.id);

    let active = Broadcast::query()
        .filter(
            Broadcast::status.eq(Broadcast::STATUS_QUEUED.to_string())
                | Broadcast::status.eq(Broadcast::STATUS_SENDING.to_string()),
        )
        .order_by(Broadcast::id.asc())
        .get()
        .await?;
    let mut broadcasts: Vec<BroadcastProgress> = active.iter().map(BroadcastProgress::of).collect();

    let finished_ids: Vec<i64> = watch_ids
        .iter()
        .copied()
        .filter(|id| !broadcasts.iter().any(|progress| progress.id == *id))
        .collect();
    if !finished_ids.is_empty() {
        let finished = Broadcast::query()
            .filter(Broadcast::id.is_in(finished_ids))
            .order_by(Broadcast::id.asc())
            .get()
            .await?;
        broadcasts.extend(finished.iter().map(BroadcastProgress::of));
    }

    Ok(AdminSnapshot {
        pending_orders,
        latest_order_id,
        broadcasts,
    })
}

fn orders_event(snapshot: &AdminSnapshot) -> Event {
    Event::new(
        "orders",
        Json(json!({
            "pending": snapshot.pending_orders,
            "latest_order_id": snapshot.latest_order_id,
        })),
    )
}

fn broadcast_event(progress: &BroadcastProgress) -> Event {
    Event::new(
        "broadcast",
        Json(json!({
            "id": progress.id,
            "status": progress.status,
            "sent": progress.sent,
            "failed": progress.failed,
            "blocked": progress.blocked,
            "total": progress.total,
        })),
    )
}

pub async fn events(user: Authenticated<User>, Query(query): Query<EventsQuery>) -> laravel::Result<EventStream> {
    require_admin(&user)?;
    let max_ticks = query.max_ticks.unwrap_or(DEFAULT_MAX_TICKS).clamp(1, DEFAULT_MAX_TICKS);

    Ok(EventStream::channel(async move |sender| {
        let mut previous: Option<AdminSnapshot> = None;
        let mut watch_ids: Vec<i64> = Vec::new();

        for tick in 0..max_ticks {
            let snapshot = admin_snapshot(&watch_ids).await?;
            let mut sent_any = false;

            let orders_changed = previous.as_ref().is_none_or(|prev| {
                prev.pending_orders != snapshot.pending_orders || prev.latest_order_id != snapshot.latest_order_id
            });
            if orders_changed {
                sender.send(orders_event(&snapshot)).await?;
                sent_any = true;
            }

            for progress in &snapshot.broadcasts {
                let changed = previous.as_ref().is_none_or(|prev| {
                    !prev
                        .broadcasts
                        .iter()
                        .any(|old| old.id == progress.id && old == progress)
                });
                if changed {
                    sender.send(broadcast_event(progress)).await?;
                    sent_any = true;
                }
            }

            if !sent_any && tick % PING_EVERY_TICKS == PING_EVERY_TICKS - 1 {
                sender.send(Event::new("ping", Json(json!({})))).await?;
            }

            watch_ids = snapshot
                .broadcasts
                .iter()
                .filter(|progress| progress.is_active())
                .map(|progress| progress.id)
                .collect();
            previous = Some(snapshot);

            if tick + 1 < max_ticks {
                laravel::task::sleep(TICK_SECONDS.seconds()).await;
            }
        }

        Ok(())
    }))
}
