use laravel::model::{BelongsTo, HasMany, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model]
pub struct Coin {
    pub id: i64,
    pub name: String,
    #[default]
    pub description: String,
    #[default]
    pub is_active: bool,
    #[default]
    pub order: i64,
    #[default]
    pub require_sender_token: bool,
    #[default]
    pub sender_token_label: String,
    /// Legacy local-disk photo path (interim implementation, superseded
    /// by `image_file_id`). Kept as a fallback for the one pre-existing
    /// local upload. `None` → the fa-coins icon is shown.
    pub image_path: Option<String>,
    /// Telegram `file_id` of the coin photo (user order 2026-12-09):
    /// uploads are sent by the bot to Telegram Group 1 and only the
    /// file_id is stored; the bytes are streamed back through the
    /// `/media/coins/{id}` proxy so the bot token is never exposed.
    pub image_file_id: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub price_tiers: HasMany<PriceTier>,
    #[has_many]
    pub receiver_accounts: HasMany<ReceiverAccount>,
    #[has_many]
    pub orders: HasMany<Order>,
}

impl Coin {
    /// Public URL of the coin's photo, in priority order: the Telegram
    /// `file_id` (streamed through the media proxy), then a legacy
    /// local-disk upload, else `None` (the fa-coins icon is shown).
    pub fn image_url(&self) -> Option<String> {
        if self.image_file_id.as_deref().is_some_and(|id| !id.is_empty()) {
            return Some(format!("/media/coins/{}", self.id));
        }
        self.image_path.as_ref().map(|path| format!("/storage/{path}"))
    }
}

#[model]
pub struct PriceTier {
    pub id: i64,
    pub coin_id: i64,
    pub min_amount: i64,
    pub max_amount: i64,
    pub price_per_k: Decimal,

    #[belongs_to]
    pub coin: BelongsTo<Coin>,
}

impl PriceTier {
    pub fn min_k(&self) -> f64 {
        self.min_amount as f64 / 1000.0
    }

    pub fn max_k(&self) -> f64 {
        self.max_amount as f64 / 1000.0
    }

    /// Source `display_range()`: e.g. `1K – 5K`.
    pub fn display_range(&self) -> String {
        fn fmt(k: f64) -> String {
            if k == k.trunc() {
                format!("{}K", k as i64)
            } else {
                format!("{k}K")
            }
        }
        format!("{} – {}", fmt(self.min_k()), fmt(self.max_k()))
    }
}

#[model]
pub struct ReceiverAccount {
    pub id: i64,
    pub coin_id: i64,
    pub username: String,
    #[default]
    pub note: String,

    #[belongs_to]
    pub coin: BelongsTo<Coin>,
}

#[model]
pub struct Order {
    pub id: i64,
    pub order_id: String,
    pub coin_id: i64,
    pub telegram_username: String,
    pub user_id: Option<i64>,
    #[default]
    pub sender_token: String,
    pub coin_amount: i64,
    pub total_amount: Decimal,
    #[default]
    pub screenshot_telegram_file_id: String,
    #[default]
    pub screenshot_url: String,
    pub screenshot_hash: Option<String>,
    /// Workstream K: the Telegram error from the last failed group
    /// send for this order (empty = sent fine or not attempted).
    pub group_send_error: Option<String>,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub coin: BelongsTo<Coin>,
    #[has_many]
    pub payments: HasMany<OrderPayment>,
}

impl Order {
    pub const STATUS_PENDING: &'static str = "pending";
    pub const STATUS_APPROVED: &'static str = "approved";
    pub const STATUS_CANCELLED: &'static str = "cancelled";

    pub fn coin_amount_k(&self) -> f64 {
        self.coin_amount as f64 / 1000.0
    }
}

#[model]
pub struct OrderPayment {
    pub id: i64,
    pub order_id: i64,
    pub payment_method_id: i64,
    pub user_number: String,
    pub amount: Decimal,
    #[default]
    pub is_global: bool,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}

/// Source `generate_order_id()`: `MIH-` + 10 chars from A-Z0-9.
/// Uniqueness is enforced by the unique index + retry at the call site.
pub fn generate_order_id() -> String {
    let suffix: String = laravel::str::random(10)
        .chars()
        .map(|c| c.to_ascii_uppercase())
        .collect();
    format!("MIH-{suffix}")
}
