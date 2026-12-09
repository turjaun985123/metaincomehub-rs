use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use crate::models::TelegramProfile;

/// Live-only feature: a broadcast message to every reachable bot user.
/// Counters are persisted per delivery outcome so progress and the
/// delivery report survive restarts.
#[model]
pub struct Broadcast {
    pub id: i64,
    pub sender_user_id: Option<i64>,
    #[default]
    pub sender_telegram_id: i64,
    pub text: String,
    /// Telegram `file_id` of the broadcast photo (workstream J); for a
    /// photo broadcast `text` holds the caption. Null = text broadcast.
    pub photo_file_id: Option<String>,
    #[default]
    pub status: String,
    #[default]
    pub total_count: i64,
    #[default]
    pub sent_count: i64,
    #[default]
    pub failed_count: i64,
    #[default]
    pub blocked_count: i64,
    pub started_at: Option<Timestamp>,
    pub finished_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub deliveries: HasMany<BroadcastDelivery>,
}

impl Broadcast {
    pub const STATUS_DRAFT: &'static str = "draft";
    pub const STATUS_AWAITING_CONFIRMATION: &'static str = "awaiting_confirmation";
    pub const STATUS_QUEUED: &'static str = "queued";
    pub const STATUS_SENDING: &'static str = "sending";
    pub const STATUS_COMPLETED: &'static str = "completed";
    pub const STATUS_CANCELLED: &'static str = "cancelled";
}

/// One row per recipient. A resumed broadcast only ever processes rows
/// still `queued` — it never restarts from zero.
#[model]
pub struct BroadcastDelivery {
    pub id: i64,
    pub broadcast_id: i64,
    pub telegram_profile_id: i64,
    pub chat_id: i64,
    #[default]
    pub status: String,
    #[default]
    pub attempts: i64,
    #[default]
    pub error: String,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub broadcast: BelongsTo<Broadcast>,
    #[belongs_to(foreign_key = "telegram_profile_id")]
    pub profile: BelongsTo<TelegramProfile>,
}

impl BroadcastDelivery {
    pub const STATUS_QUEUED: &'static str = "queued";
    pub const STATUS_SENT: &'static str = "sent";
    pub const STATUS_FAILED: &'static str = "failed";
    pub const STATUS_BLOCKED: &'static str = "blocked";
}

/// A bot-side admin session opened by `/admin <username> <password>`.
#[model]
pub struct BotAdminSession {
    pub id: i64,
    pub telegram_id: i64,
    pub user_id: i64,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
