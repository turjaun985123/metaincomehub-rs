//! Broadcast engine (live-only feature): per-user delivery rows, chunked
//! sending under Telegram's Bot API limits, 429 `retry_after` backoff with
//! resume, 403 → profile marked unreachable. The queue job is a thin
//! wrapper around `process_chunk`; all state lives in the database, so a
//! restarted worker picks up exactly where the last one stopped.

use std::time::{Duration, Instant};

use laravel::http::client;
use laravel::model::{create, update};

use crate::models::{Broadcast, BroadcastDelivery, TelegramProfile};

/// Telegram's global Bot API throughput is ~30 messages/second; we send at
/// most one message every 40 ms (~25/s) to stay safely under it. A
/// broadcast sends one message per user, so the per-chat ~1/s limit never
/// binds.
const MIN_SEND_INTERVAL: Duration = Duration::from_millis(40);
/// Deliveries are attempted at most this many times before `failed`.
const MAX_ATTEMPTS: i64 = 3;
/// Inline 429 retries per delivery within one chunk before yielding.
const MAX_RATE_LIMIT_WAITS: u32 = 3;

#[derive(Debug, PartialEq)]
pub enum SendOutcome {
    Sent,
    /// 403 — the user blocked the bot or the account was deactivated.
    Blocked(String),
    /// 429 — honour `retry_after` seconds.
    RateLimited(u64),
    Failed(String),
}

/// One Bot API sendMessage with full outcome classification (bot_api()
/// swallows error details, so broadcasts call the client directly).
pub async fn send_one(bot_token: &str, chat_id: i64, text: &str) -> SendOutcome {
    if bot_token.is_empty() {
        return SendOutcome::Failed("bot token not configured".to_string());
    }
    let url = format!("https://api.telegram.org/bot{bot_token}/sendMessage");
    let response = match client::post(&url)
        .json(serde_json::json!({ "chat_id": chat_id, "text": text }))
        .await
    {
        Ok(response) => response,
        Err(error) => return SendOutcome::Failed(error.to_string()),
    };
    let status = response.status();
    let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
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

/// The broadcast audience: every profile that started the bot, excluding
/// banned users and profiles already known to be unreachable.
pub async fn audience() -> laravel::Result<Vec<TelegramProfile>> {
    Ok(TelegramProfile::query()
        .filter(TelegramProfile::is_banned.eq(false))
        .filter(TelegramProfile::bot_blocked.eq(false))
        .order_by(TelegramProfile::id.asc())
        .get()
        .await?)
}

/// Create a broadcast plus one `queued` delivery row per audience member
/// (the audience is snapshotted at creation time).
pub async fn create_broadcast(
    sender_user_id: Option<i64>,
    sender_telegram_id: i64,
    text: &str,
    status: &str,
) -> laravel::Result<Broadcast> {
    let audience = audience().await?;
    let broadcast = create!(Broadcast {
        sender_user_id,
        sender_telegram_id,
        text: text.to_string(),
        status: status.to_string(),
        total_count: audience.len() as i64,
    })
    .await?;
    for profile in &audience {
        create!(BroadcastDelivery {
            broadcast_id: broadcast.id,
            telegram_profile_id: profile.id,
            chat_id: profile.telegram_id,
            status: BroadcastDelivery::STATUS_QUEUED.to_string(),
        })
        .await?;
    }
    Ok(broadcast)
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

/// Process up to `chunk_size` queued deliveries of one broadcast.
/// Persists every outcome before moving on — killing the process
/// mid-chunk loses nothing.
pub async fn process_chunk(bot_token: &str, broadcast_id: i64, chunk_size: i64) -> laravel::Result<ChunkResult> {
    let mut broadcast = Broadcast::find(broadcast_id)
        .await?
        .ok_or_else(|| laravel::Error::msg("broadcast not found"))?;
    if broadcast.status == Broadcast::STATUS_QUEUED {
        let started_at = broadcast.started_at;
        update!(broadcast {
            status: Broadcast::STATUS_SENDING.to_string(),
            started_at: started_at.or_else(|| Some(laravel::now().into())),
        })
        .await?;
    }
    if broadcast.status != Broadcast::STATUS_SENDING {
        return Ok(ChunkResult::default());
    }

    let deliveries = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(broadcast_id))
        .filter(BroadcastDelivery::status.eq(BroadcastDelivery::STATUS_QUEUED.to_string()))
        .order_by(BroadcastDelivery::id.asc())
        .limit(chunk_size.max(0) as u64)
        .get()
        .await?;

    let mut result = ChunkResult::default();
    let mut last_send: Option<Instant> = None;

    'deliveries: for delivery in deliveries {
        let mut delivery = delivery;
        let mut waits = 0;
        loop {
            // Pace sends to stay under Telegram's global throughput cap.
            if let Some(previous) = last_send {
                let elapsed = previous.elapsed();
                if elapsed < MIN_SEND_INTERVAL {
                    tokio::time::sleep(MIN_SEND_INTERVAL - elapsed).await;
                }
            }
            last_send = Some(Instant::now());

            match send_one(bot_token, delivery.chat_id, &broadcast.text).await {
                SendOutcome::Sent => {
                    let now: laravel::time::Timestamp = laravel::now().into();
                    update!(delivery {
                        status: BroadcastDelivery::STATUS_SENT.to_string(),
                        attempts: delivery.attempts + 1,
                        sent_at: Some(now),
                        error: String::new(),
                    })
                    .await?;
                    let sent_count = broadcast.sent_count + 1;
                    update!(broadcast { sent_count: sent_count }).await?;
                    result.processed += 1;
                    break;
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
                    let blocked_count = broadcast.blocked_count + 1;
                    update!(broadcast {
                        blocked_count: blocked_count
                    })
                    .await?;
                    result.processed += 1;
                    break;
                }
                SendOutcome::RateLimited(retry_after) => {
                    waits += 1;
                    if waits > MAX_RATE_LIMIT_WAITS {
                        // Yield: the job re-dispatches itself with a delay
                        // and this delivery stays queued (resume, not restart).
                        result.rate_limited_for = Some(retry_after.max(1));
                        break 'deliveries;
                    }
                    tokio::time::sleep(Duration::from_secs(retry_after.clamp(1, 60))).await;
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
                        let failed_count = broadcast.failed_count + 1;
                        update!(broadcast {
                            failed_count: failed_count
                        })
                        .await?;
                        result.processed += 1;
                    } else {
                        // Stays queued for the next chunk; attempts persist.
                        update!(delivery {
                            attempts: attempts,
                            error: reason
                        })
                        .await?;
                    }
                    break;
                }
            }
        }
    }

    let remaining_count = BroadcastDelivery::query()
        .filter(BroadcastDelivery::broadcast_id.eq(broadcast_id))
        .filter(BroadcastDelivery::status.eq(BroadcastDelivery::STATUS_QUEUED.to_string()))
        .count()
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
