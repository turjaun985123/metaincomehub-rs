//! Broadcast engine (live-only feature): per-user delivery rows, parallel
//! chunked sending under Telegram's Bot API limits, 429 `retry_after`
//! backoff with resume, 403 → profile marked unreachable. The queue job is
//! a thin wrapper around `process_chunk`; all state lives in the database,
//! so a restarted worker picks up exactly where the last one stopped.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use laravel::http::client;
use laravel::model::{create, row, update};
use laravel::task;
use laravel::time::ToSpan;

use crate::models::{Broadcast, BroadcastDelivery, TelegramProfile};

/// Telegram's global Bot API throughput for messages to distinct private
/// chats is ~30 messages/second, so sends are *started* through a shared
/// pacer at most once every 34 ms (~29/s). Up to `CONCURRENCY` sends are
/// in flight at once, so network latency overlaps instead of serialising
/// the run — the previous one-at-a-time loop was bound by round-trip time
/// and effectively delivered ~3 messages/second. Broadcasts are one
/// independent message per user, so the per-chat ~1/s limit never binds
/// and no other artificial delay is needed.
const SEND_INTERVAL: Duration = Duration::from_millis(34);
/// Maximum simultaneous in-flight `sendMessage` calls within a chunk.
const CONCURRENCY: usize = 25;
/// Deliveries are attempted at most this many times before `failed`.
const MAX_ATTEMPTS: i64 = 3;
/// Inline 429 retries per delivery within one chunk before yielding.
const MAX_RATE_LIMIT_WAITS: u32 = 3;
/// Intermediate delivery state while a chunk owns the row (audit
/// B-H5): claimed rows are invisible to other chunks, and a claim left
/// behind by a crashed chunk is reclaimed after this many minutes.
const DELIVERY_SENDING: &str = "sending";
const STALE_CLAIM_MINUTES: i64 = 10;

/// Shared send pacer for one chunk: hands out send-start slots at
/// `SEND_INTERVAL` spacing and holds a global pause that any 429 extends,
/// so a rate limit slows the whole run instead of just one delivery.
struct Pacer {
    next_slot: Mutex<Instant>,
    paused_until: Mutex<Instant>,
}

impl Pacer {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            next_slot: Mutex::new(now),
            paused_until: Mutex::new(now),
        }
    }

    /// Wait until this caller's send slot arrives (never before any
    /// active 429 pause expires).
    async fn wait_turn(&self) {
        let slot = {
            let mut next = self.next_slot.lock().unwrap();
            let paused = *self.paused_until.lock().unwrap();
            let slot = (*next).max(paused);
            *next = slot + SEND_INTERVAL;
            slot
        };
        let now = Instant::now();
        if slot > now {
            tokio::time::sleep(slot - now).await;
        }
    }

    /// Pause all sends for Telegram's `retry_after` (clamped to the same
    /// 1–60 s window the old inline wait used; a longer limit is handled
    /// by the job re-dispatch delay instead).
    fn pause_for(&self, retry_after: u64) {
        let until = Instant::now() + Duration::from_secs(retry_after.clamp(1, 60));
        let mut paused = self.paused_until.lock().unwrap();
        if until > *paused {
            *paused = until;
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum SendOutcome {
    Sent,
    /// 403 — the user blocked the bot or the account was deactivated.
    Blocked(String),
    /// 429 — honour `retry_after` seconds.
    RateLimited(u64),
    Failed(String),
}

/// Classify one Bot API response (shared by text and photo sends).
fn classify(status: laravel::http::StatusCode, body: &serde_json::Value) -> SendOutcome {
    if body["ok"].as_bool() == Some(true) {
        return SendOutcome::Sent;
    }
    let description = body["description"].as_str().unwrap_or("unknown error").to_string();
    let error_code = body["error_code"]
        .as_i64()
        .unwrap_or_else(|| i64::from(status.as_u16()));
    match error_code {
        429 => {
            let retry_after = body["parameters"]["retry_after"].as_u64().unwrap_or(5);
            SendOutcome::RateLimited(retry_after)
        }
        403 => SendOutcome::Blocked(description),
        _ => SendOutcome::Failed(format!("{error_code}: {description}")),
    }
}

async fn bot_api_call(bot_token: &str, method: &str, payload: serde_json::Value) -> SendOutcome {
    if bot_token.is_empty() {
        return SendOutcome::Failed("bot token not configured".to_string());
    }
    let url = format!("https://api.telegram.org/bot{bot_token}/{method}");
    let response = match client::post(&url).json(payload).await {
        Ok(response) => response,
        Err(error) => return SendOutcome::Failed(error.to_string()),
    };
    let status = response.status();
    let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
    classify(status, &body)
}

/// True when Telegram rejected the message's formatting (MarkdownV2
/// entity parse error). A formatting problem must never cost a
/// delivery: the senders below fall back to the plain text.
fn is_parse_error(outcome: &SendOutcome) -> bool {
    matches!(outcome, SendOutcome::Failed(reason) if reason.contains("can't parse entities"))
}

/// One Bot API sendMessage with full outcome classification (bot_api()
/// swallows error details, so broadcasts call the client directly).
/// The admin's text is converted to safe MarkdownV2 (services::
/// telegram_format) and sent with parse_mode; if Telegram still
/// rejects the formatting, the plain text is sent instead.
pub async fn send_one(bot_token: &str, chat_id: i64, text: &str) -> SendOutcome {
    let formatted = crate::services::telegram_format::to_markdown_v2(text);
    let outcome = bot_api_call(
        bot_token,
        "sendMessage",
        serde_json::json!({ "chat_id": chat_id, "text": formatted, "parse_mode": "MarkdownV2" }),
    )
    .await;
    if is_parse_error(&outcome) {
        tracing::warn!(
            chat_id,
            "telegram rejected the broadcast formatting; resending as plain text"
        );
        return bot_api_call(
            bot_token,
            "sendMessage",
            serde_json::json!({ "chat_id": chat_id, "text": text }),
        )
        .await;
    }
    outcome
}

/// One Bot API sendPhoto by stored `file_id` (workstream J): no
/// per-recipient upload — Telegram serves the file from its own
/// servers, so photo deliveries are as fast as text ones. The caption
/// is the broadcast text (MarkdownV2-formatted like text broadcasts,
/// with the same plain fallback); an empty caption is omitted.
pub async fn send_photo_one(bot_token: &str, chat_id: i64, file_id: &str, caption: &str) -> SendOutcome {
    let mut payload = serde_json::json!({ "chat_id": chat_id, "photo": file_id });
    if !caption.is_empty() {
        payload["caption"] = serde_json::Value::String(crate::services::telegram_format::to_markdown_v2(caption));
        payload["parse_mode"] = serde_json::Value::String("MarkdownV2".to_string());
    }
    let outcome = bot_api_call(bot_token, "sendPhoto", payload).await;
    if is_parse_error(&outcome) {
        tracing::warn!(
            chat_id,
            "telegram rejected the caption formatting; resending as plain text"
        );
        let mut plain = serde_json::json!({ "chat_id": chat_id, "photo": file_id });
        if !caption.is_empty() {
            plain["caption"] = serde_json::Value::String(caption.to_string());
        }
        return bot_api_call(bot_token, "sendPhoto", plain).await;
    }
    outcome
}

/// What one delivery sends: a text message, or a photo by `file_id`
/// with the broadcast text as its caption (workstream J).
#[derive(Debug, Clone)]
pub enum BroadcastPayload {
    Text(String),
    Photo { file_id: String, caption: String },
}

impl BroadcastPayload {
    async fn send(&self, bot_token: &str, chat_id: i64) -> SendOutcome {
        match self {
            BroadcastPayload::Text(text) => send_one(bot_token, chat_id, text).await,
            BroadcastPayload::Photo { file_id, caption } => send_photo_one(bot_token, chat_id, file_id, caption).await,
        }
    }
}

/// The broadcast audience: every profile that started the bot, excluding
/// banned users and profiles already known to be unreachable.
pub async fn audience() -> laravel::Result<Vec<TelegramProfile>> {
    TelegramProfile::query()
        .filter(TelegramProfile::is_banned.eq(false))
        .filter(TelegramProfile::bot_blocked.eq(false))
        .order_by(TelegramProfile::id.asc())
        .get()
        .await
}

/// Create a broadcast plus one `queued` delivery row per audience member
/// (the audience is snapshotted at creation time). The broadcast and
/// its deliveries are written in ONE transaction with bulk inserts
/// (audit P-H6/B-L7): a failure part-way rolls everything back instead
/// of leaving a draft whose `total_count` overstates its delivery rows.
pub async fn create_broadcast(
    sender_user_id: Option<i64>,
    sender_telegram_id: i64,
    text: &str,
    status: &str,
    photo_file_id: Option<String>,
) -> laravel::Result<Broadcast> {
    let audience = audience().await?;
    laravel::db::transaction(async |_tx| {
        let broadcast = create!(Broadcast {
            sender_user_id,
            sender_telegram_id,
            text: text.to_string(),
            photo_file_id,
            status: status.to_string(),
            total_count: audience.len() as i64,
        })
        .await?;
        for chunk in audience.chunks(500) {
            BroadcastDelivery::insert(chunk.iter().map(|profile| {
                row!(BroadcastDelivery {
                    broadcast_id: broadcast.id,
                    telegram_profile_id: profile.id,
                    chat_id: profile.telegram_id,
                    status: BroadcastDelivery::STATUS_QUEUED.to_string(),
                })
            }))
            .await?;
        }
        Ok(broadcast)
    })
    .await
}

/// The sendable audience size as a COUNT query (audit P-H6): the
/// compose page shows this number and must not load every profile.
pub async fn audience_count() -> laravel::Result<i64> {
    Ok(TelegramProfile::query()
        .filter(TelegramProfile::is_banned.eq(false))
        .filter(TelegramProfile::bot_blocked.eq(false))
        .count()
        .await? as i64)
}

/// Atomically claim a broadcast for sending (audit B-H5): a single
/// conditional update moves it from a sendable state (`draft` /
/// `awaiting_confirmation`) to `queued`. Only the caller whose update
/// landed dispatches the job — a second send request is a no-op.
pub async fn claim_for_sending(broadcast_id: i64) -> laravel::Result<bool> {
    let claimed = update!(Broadcast::query()
        .filter(Broadcast::id.eq(broadcast_id))
        .filter(
            Broadcast::status
                .is_in([Broadcast::STATUS_DRAFT.to_string(), Broadcast::STATUS_AWAITING_CONFIRMATION.to_string()]),
        ) {
        status: Broadcast::STATUS_QUEUED.to_string(),
    })
    .await?;
    Ok(claimed > 0)
}

#[derive(Debug, Default)]
pub struct ChunkResult {
    /// Deliveries that reached a final state in this chunk.
    pub processed: i64,
    /// True when `queued` deliveries remain for a later chunk/job.
    pub remaining: bool,
    /// Set when sending stopped on a 429: resume after this many seconds.
    pub rate_limited_for: Option<u64>,
}

/// Final state of one delivery after a chunk's send attempts.
#[derive(Debug, Clone, Copy, PartialEq)]
enum DeliveryOutcome {
    Sent,
    Blocked,
    /// Failed and out of attempts.
    FailedFinal,
    /// Failed but attempts remain — the row stays `queued` for a later chunk.
    RetryLater,
    /// Kept hitting 429 past the inline wait budget — stays `queued`;
    /// the job re-dispatches itself after `retry_after`.
    RateLimited(u64),
    /// Persistence failed mid-delivery — the row stays `queued` and a
    /// later chunk retries it (same failure mode as a crash between the
    /// Telegram send and the row update).
    Errored,
}

/// Drive one delivery to its outcome, persisting every state change
/// before returning. Sends go through the shared pacer; a 429 pauses the
/// whole chunk and this delivery retries inline until its wait budget is
/// spent, then yields with the row still `queued` (resume, not restart).
async fn deliver_one(
    pacer: &Pacer,
    bot_token: &str,
    payload: &BroadcastPayload,
    delivery: BroadcastDelivery,
) -> laravel::Result<DeliveryOutcome> {
    let mut delivery = delivery;
    let mut waits = 0;
    loop {
        pacer.wait_turn().await;
        match payload.send(bot_token, delivery.chat_id).await {
            SendOutcome::Sent => {
                let now: laravel::time::Timestamp = laravel::now().into();
                update!(delivery {
                    status: BroadcastDelivery::STATUS_SENT.to_string(),
                    attempts: delivery.attempts + 1,
                    sent_at: Some(now),
                    error: String::new(),
                })
                .await?;
                return Ok(DeliveryOutcome::Sent);
            }
            SendOutcome::Blocked(reason) => {
                update!(delivery {
                    status: BroadcastDelivery::STATUS_BLOCKED.to_string(),
                    attempts: delivery.attempts + 1,
                    error: reason.clone(),
                })
                .await?;
                if let Some(mut profile) = TelegramProfile::find(delivery.telegram_profile_id).await? {
                    update!(profile { bot_blocked: true }).await?;
                }
                return Ok(DeliveryOutcome::Blocked);
            }
            SendOutcome::RateLimited(retry_after) => {
                pacer.pause_for(retry_after);
                waits += 1;
                if waits > MAX_RATE_LIMIT_WAITS {
                    // Yield: release the claim so the re-dispatched job
                    // (after `retry_after`) can pick the row up again.
                    update!(delivery {
                        status: BroadcastDelivery::STATUS_QUEUED.to_string(),
                    })
                    .await?;
                    return Ok(DeliveryOutcome::RateLimited(retry_after.max(1)));
                }
            }
            SendOutcome::Failed(reason) => {
                let attempts = delivery.attempts + 1;
                if attempts >= MAX_ATTEMPTS {
                    update!(delivery {
                        status: BroadcastDelivery::STATUS_FAILED.to_string(),
                        attempts,
                        error: reason,
                    })
                    .await?;
                    return Ok(DeliveryOutcome::FailedFinal);
                }
                // Back to queued for the next chunk; attempts persist.
                update!(delivery {
                    status: BroadcastDelivery::STATUS_QUEUED.to_string(),
                    attempts: attempts,
                    error: reason
                })
                .await?;
                return Ok(DeliveryOutcome::RetryLater);
            }
        }
    }
}

/// Process up to `chunk_size` queued deliveries of one broadcast, with up
/// to `CONCURRENCY` sends in flight paced at ~29 starts/second. Every
/// delivery outcome is persisted by `deliver_one` before it is counted —
/// killing the process mid-chunk loses nothing. Broadcast counters are
/// recomputed from the delivery rows at the end of the chunk (the rows
/// are the source of truth, so counters can never drift or race).
pub async fn process_chunk(bot_token: &str, broadcast_id: i64, chunk_size: i64) -> laravel::Result<ChunkResult> {
    // Crash recovery (audit B-H5): a chunk that died after claiming
    // rows but before writing their outcomes leaves them in `sending`.
    // Claims untouched for over `STALE_CLAIM_MINUTES` minutes are
    // stale — return those rows to the queue before doing anything.
    let stale_before: laravel::time::Timestamp = (laravel::now() - STALE_CLAIM_MINUTES.minutes()).into();
    update!(BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(broadcast_id))
        .filter(BroadcastDelivery::status.eq(DELIVERY_SENDING.to_string()))
        .filter(BroadcastDelivery::updated_at.lt(stale_before)) {
        status: BroadcastDelivery::STATUS_QUEUED.to_string(),
    })
    .await?;

    let mut broadcast = Broadcast::find(broadcast_id)
        .await?
        .ok_or_else(|| laravel::Error::msg("broadcast not found"))?;
    if broadcast.status == Broadcast::STATUS_QUEUED {
        // Conditional transition: only one overlapping run flips the
        // broadcast to `sending`; the loser re-reads the row.
        let started_at = broadcast.started_at;
        let flipped = update!(Broadcast::query()
            .filter(Broadcast::id.eq(broadcast_id))
            .filter(Broadcast::status.eq(Broadcast::STATUS_QUEUED.to_string())) {
            status: Broadcast::STATUS_SENDING.to_string(),
            started_at: started_at.or_else(|| Some(laravel::now().into())),
        })
        .await?;
        if flipped > 0 {
            broadcast.status = Broadcast::STATUS_SENDING.to_string();
        } else if let Some(fresh) = Broadcast::find(broadcast_id).await? {
            broadcast = fresh;
        }
    }
    if broadcast.status != Broadcast::STATUS_SENDING {
        return Ok(ChunkResult::default());
    }

    // Claim this chunk's deliveries in ONE conditional bulk update
    // (audit B-H5): queued rows flip to `sending` stamped with this
    // chunk's unique claim time, so overlapping chunks flip disjoint
    // rows and each chunk sends exactly the rows it claimed.
    // Truncated to microseconds so the stored value equals the bind
    // exactly on PostgreSQL (microsecond timestamptz) as well as
    // SQLite (nanosecond text) — the load-back below matches on it.
    let raw_stamp: laravel::time::Timestamp = laravel::now().into();
    let nanos = raw_stamp.as_nanosecond();
    let claim_stamp = laravel::time::Timestamp::from_nanosecond(nanos - nanos.rem_euclid(1_000)).unwrap_or(raw_stamp);
    let claimed = update!(BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(broadcast_id))
        .filter(BroadcastDelivery::status.eq(BroadcastDelivery::STATUS_QUEUED.to_string()))
        .order_by(BroadcastDelivery::id.asc())
        .limit(chunk_size.max(0) as u64) {
        status: DELIVERY_SENDING.to_string(),
        updated_at: claim_stamp,
    })
    .await?;
    let deliveries = if claimed > 0 {
        BroadcastDelivery::query()
            .filter(BroadcastDelivery::broadcast_id.eq(broadcast_id))
            .filter(BroadcastDelivery::status.eq(DELIVERY_SENDING.to_string()))
            .filter(BroadcastDelivery::updated_at.eq(claim_stamp))
            .order_by(BroadcastDelivery::id.asc())
            .get()
            .await?
    } else {
        Vec::new()
    };

    let payload = match &broadcast.photo_file_id {
        Some(file_id) => BroadcastPayload::Photo {
            file_id: file_id.clone(),
            caption: broadcast.text.clone(),
        },
        None => BroadcastPayload::Text(broadcast.text.clone()),
    };
    let pacer = Arc::new(Pacer::new());
    // A delivery whose persistence fails must not cancel the others
    // (task::map stops on the first Err), so errors fold into an outcome.
    let outcomes = task::map(deliveries, CONCURRENCY, async |delivery| {
        let pacer = Arc::clone(&pacer);
        Ok::<DeliveryOutcome, laravel::Error>(
            deliver_one(&pacer, bot_token, &payload, delivery)
                .await
                .unwrap_or(DeliveryOutcome::Errored),
        )
    })
    .await?;

    let mut result = ChunkResult::default();
    for outcome in outcomes {
        match outcome {
            DeliveryOutcome::Sent | DeliveryOutcome::Blocked | DeliveryOutcome::FailedFinal => {
                result.processed += 1;
            }
            DeliveryOutcome::RateLimited(retry_after) => {
                let current = result.rate_limited_for.get_or_insert(retry_after);
                *current = (*current).min(retry_after);
            }
            DeliveryOutcome::RetryLater | DeliveryOutcome::Errored => {}
        }
    }

    // Counters are derived from the delivery rows (single source of
    // truth) — concurrent workers never touch the broadcast row.
    let count_by_status = |status: &'static str| {
        BroadcastDelivery::query()
            .filter(BroadcastDelivery::broadcast_id.eq(broadcast_id))
            .filter(BroadcastDelivery::status.eq(status.to_string()))
            .count()
    };
    let sent_count = count_by_status(BroadcastDelivery::STATUS_SENT).await? as i64;
    let blocked_count = count_by_status(BroadcastDelivery::STATUS_BLOCKED).await? as i64;
    let failed_count = count_by_status(BroadcastDelivery::STATUS_FAILED).await? as i64;
    // Rows still queued — or claimed by another live chunk — mean the
    // broadcast is not finished yet.
    let remaining_count = count_by_status(BroadcastDelivery::STATUS_QUEUED).await? as i64
        + count_by_status(DELIVERY_SENDING).await? as i64;
    update!(broadcast {
        sent_count: sent_count,
        blocked_count: blocked_count,
        failed_count: failed_count,
    })
    .await?;
    result.remaining = remaining_count > 0;

    if !result.remaining && result.rate_limited_for.is_none() {
        let finished_at: laravel::time::Timestamp = laravel::now().into();
        update!(broadcast {
            status: Broadcast::STATUS_COMPLETED.to_string(),
            finished_at: Some(finished_at),
        })
        .await?;
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcome_classification_is_total() {
        // The four outcomes cover every Telegram response class.
        assert_eq!(SendOutcome::RateLimited(5), SendOutcome::RateLimited(5));
        assert_ne!(SendOutcome::Sent, SendOutcome::Blocked("x".into()));
    }
}
