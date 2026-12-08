use laravel::model::{BelongsTo, HasMany, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use laravel::time::civil::{Date, Time};

#[model(table = "submission_sessions")]
pub struct SubmissionSession {
    pub id: i64,
    pub title: String,
    #[default]
    pub description: String,
    pub open_time: Time,
    pub close_time: Time,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many(foreign_key = "session_id")]
    pub columns: HasMany<SessionColumn>,
    #[has_many(foreign_key = "session_id")]
    pub pricing_tiers: HasMany<SessionPricingTier>,
    #[has_many(foreign_key = "session_id")]
    pub submissions: HasMany<Submission>,
}

impl SubmissionSession {
    /// Source `is_open`: daily window, overnight-aware (close < open wraps midnight).
    pub fn is_open_at(&self, now: Time) -> bool {
        if !self.is_active {
            return false;
        }
        if self.open_time <= self.close_time {
            self.open_time <= now && now <= self.close_time
        } else {
            now >= self.open_time || now <= self.close_time
        }
    }

    /// Source `today_target_date`: the logical date a submission right now belongs to.
    pub fn target_date_at(&self, today: Date, now: Time) -> Date {
        if self.open_time <= self.close_time {
            return today;
        }
        if now >= self.open_time {
            today.tomorrow().unwrap_or(today)
        } else {
            today
        }
    }
}

#[model]
pub struct SessionColumn {
    pub id: i64,
    pub session_id: i64,
    pub column_type: String,
    pub label: String,
    pub column_index: i64,
    #[default]
    pub is_required: bool,
    #[default]
    pub order: i64,

    #[belongs_to(foreign_key = "session_id")]
    pub session: BelongsTo<SubmissionSession>,
}

#[model(table = "session_pricing_tiers")]
pub struct SessionPricingTier {
    pub id: i64,
    pub session_id: i64,
    pub min_count: i64,
    pub max_count: Option<i64>,
    pub price_per_ok: Decimal,

    #[belongs_to(foreign_key = "session_id")]
    pub session: BelongsTo<SubmissionSession>,
}

#[model]
pub struct Submission {
    pub id: i64,
    pub session_id: i64,
    pub target_date: Date,
    pub telegram_username: String,
    pub user_id: Option<i64>,
    #[default]
    pub id_count: i64,
    #[default]
    pub ok_count: i64,
    #[default]
    pub uploaded_file_name: String,
    #[default]
    pub submitted_at: Timestamp,
    pub ip_address: Option<String>,

    #[belongs_to(foreign_key = "session_id")]
    pub session: BelongsTo<SubmissionSession>,
    #[has_many]
    pub payments: HasMany<SubmissionPayment>,
    #[has_many]
    pub rows: HasMany<SubmissionLine>,
}

#[model]
pub struct SubmissionPayment {
    pub id: i64,
    pub submission_id: i64,
    pub payment_method_id: i64,
    pub payment_number: String,
    #[default]
    pub is_global: bool,

    #[belongs_to]
    pub submission: BelongsTo<Submission>,
}

/// Named `SubmissionLine` because the `#[model]` macro generates a
/// `SubmissionRow` row type for `Submission` itself (E0428 in CI).
#[model(table = "submission_rows")]
pub struct SubmissionLine {
    pub id: i64,
    pub submission_id: i64,
    pub username: String,
    pub row_data: serde_json::Value,
    #[default]
    pub is_duplicate: bool,
    #[default]
    pub is_ok: bool,

    #[belongs_to]
    pub submission: BelongsTo<Submission>,
}

#[model]
pub struct ProcessedReport {
    pub id: i64,
    pub session_id: i64,
    pub target_date: Date,
    pub ok_list_file_name: String,
    #[default]
    pub total_ok_usernames: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "session_id")]
    pub session: BelongsTo<SubmissionSession>,
}
