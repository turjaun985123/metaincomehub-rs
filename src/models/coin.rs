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
    /// Hide coin (user order 2026-12-09): hidden coins are excluded
    /// from every public surface (they behave like inactive coins
    /// there) and move to the admin list's "Hidden coins" section.
    /// Independent of `is_active`.
    #[default]
    pub is_hidden: bool,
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
    /// Raw-coin bounds held as exact decimals (user order 2026-12-09):
    /// tiers are entered in K with up to 6 decimal places, so a bound
    /// can be 1000.001 raw (= 1.000001K) — an integer column cannot
    /// hold that. Semantics stay raw coins; K is an entry/display unit.
    pub min_amount: Decimal,
    pub max_amount: Decimal,
    pub price_per_k: Decimal,

    #[belongs_to]
    pub coin: BelongsTo<Coin>,
}

/// Format a K value with trailing zeros trimmed: `1.5K`, never `1.500000K`.
pub fn format_k(k: &Decimal) -> String {
    format!("{}K", k.normalized())
}

impl PriceTier {
    /// Tier start in K (thousands of coins), exact decimal.
    pub fn min_k(&self) -> Decimal {
        self.min_amount.clone() / Decimal::from(1000)
    }

    /// Tier end in K (thousands of coins), exact decimal.
    pub fn max_k(&self) -> Decimal {
        self.max_amount.clone() / Decimal::from(1000)
    }

    /// Source `display_range()`: e.g. `1K – 5K`, `1.000001K – 2.123456K`.
    pub fn display_range(&self) -> String {
        format!("{} – {}", format_k(&self.min_k()), format_k(&self.max_k()))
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
    /// Raw coin amount, exact Decimal (audit B-H1): fractional raw
    /// amounts exist (a tier can start at 1000.001 raw), so this is
    /// decimal(18,6) since migration 000014, never an integer/f64.
    pub coin_amount: Decimal,
    pub total_amount: Decimal,
    #[default]
    pub screenshot_telegram_file_id: String,
    #[default]
    pub screenshot_url: String,
    pub screenshot_hash: Option<String>,
    /// Workstream K: the Telegram error from the last failed group
    /// send for this order (empty = sent fine or not attempted).
    pub group_send_error: Option<String>,
    /// Decision D1 (2026-12-11): group-send marker — 'sending' is
    /// persisted before the submit response, then resolved to 'sent'
    /// or 'failed' by the background send. Stuck 'sending' = process
    /// died mid-send; never auto-cleared. Empty = legacy/no screenshot.
    #[default]
    pub group_send_state: String,
    pub group_send_started_at: Option<Timestamp>,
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

    pub const GROUP_SEND_SENDING: &'static str = "sending";
    pub const GROUP_SEND_SENT: &'static str = "sent";
    pub const GROUP_SEND_FAILED: &'static str = "failed";

    /// Display state for the admin panel: the persisted marker, with
    /// legacy inline-era rows (empty marker) derived from what they
    /// recorded — a file_id means sent, an error means failed.
    pub fn group_send_display_state(&self) -> &'static str {
        match self.group_send_state.as_str() {
            Self::GROUP_SEND_SENDING => Self::GROUP_SEND_SENDING,
            Self::GROUP_SEND_SENT => Self::GROUP_SEND_SENT,
            Self::GROUP_SEND_FAILED => Self::GROUP_SEND_FAILED,
            _ if !self.screenshot_telegram_file_id.is_empty() => Self::GROUP_SEND_SENT,
            _ if self.group_send_error.is_some() => Self::GROUP_SEND_FAILED,
            _ => "",
        }
    }

    /// Order amount in K, exact decimal (display + message formatting;
    /// kept off f64 so 6dp-era values never drift).
    pub fn coin_amount_k(&self) -> Decimal {
        self.coin_amount.clone() / Decimal::from(1000)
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
