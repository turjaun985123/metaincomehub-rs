//! Queue job for bulk order-action seller notifications (audit
//! P-M7): bulk approve/cancel used to await one Telegram HTTP
//! round-trip per order inside the admin's request — 100 orders meant
//! 100 sequential calls and partial completion on timeout. The
//! handler now transitions statuses, dispatches this job once, and
//! answers immediately; the worker sends the DMs.

use laravel::config::Section;
use laravel::queue::{Queueable, job};

use crate::config::services::Telegram;
use crate::models::Order;
use crate::services::telegram;

#[derive(Queueable)]
pub struct NotifyOrderStatuses {
    pub order_ids: Vec<i64>,
}

#[job]
impl NotifyOrderStatuses {
    async fn handle(self, telegram_config: Section<Telegram>) -> laravel::Result<()> {
        let bot_token = telegram_config.bot_token();
        for order_id in self.order_ids {
            let Some(order) = Order::find(order_id).await? else {
                continue;
            };
            if let Err(error) = telegram::notify_order_status(bot_token, &order).await {
                // One seller's failed DM must not stop the rest.
                tracing::warn!(%error, order_id, "bulk order status notification failed");
            }
        }
        Ok(())
    }
}
