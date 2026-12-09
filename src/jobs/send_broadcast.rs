//! Queue job that drives one broadcast to completion in chunks.
//! All progress is persisted per delivery, so the job (or a worker
//! restart) resumes exactly where it stopped; on a 429 it re-dispatches
//! itself with the `retry_after` delay instead of hammering the API.

use laravel::config::Section;
use laravel::queue::{Queueable, job};
use laravel::time::ToSpan;

use crate::config::services::Telegram;
use crate::services::broadcast;

/// Deliveries processed per chunk run before yielding to a fresh job.
/// At the engine's ~29 sends/second a 250-delivery chunk takes ~9 s.
const CHUNK_SIZE: i64 = 250;
/// Max chunks one job execution drives before re-dispatching itself.
const MAX_CHUNKS_PER_RUN: u32 = 5;

#[derive(Queueable)]
pub struct SendBroadcast {
    pub broadcast_id: i64,
}

#[job]
impl SendBroadcast {
    async fn handle(self, telegram: Section<Telegram>) -> laravel::Result<()> {
        let bot_token = telegram.bot_token().to_string();
        let mut resume_delay_secs: i64 = 1;

        for _ in 0..MAX_CHUNKS_PER_RUN {
            let result = broadcast::process_chunk(&bot_token, self.broadcast_id, CHUNK_SIZE).await?;
            if let Some(secs) = result.rate_limited_for {
                resume_delay_secs = i64::try_from(secs.max(1)).unwrap_or(3600);
                break;
            }
            if !result.remaining {
                return Ok(());
            }
        }

        // More deliveries remain (or Telegram asked us to slow down):
        // re-dispatch — queued rows are the resume state.
        SendBroadcast {
            broadcast_id: self.broadcast_id,
        }
        .dispatch()
        .delay(resume_delay_secs.seconds())
        .await?;
        Ok(())
    }
}
