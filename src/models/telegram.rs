use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct TelegramProfile {
    pub id: i64,
    pub user_id: i64,
    pub telegram_id: i64,
    #[default]
    pub username: String,
    #[default]
    pub first_name: String,
    #[default]
    pub last_name: String,
    #[default]
    pub language_code: String,
    #[default]
    pub is_premium: bool,
    #[default]
    pub is_banned: bool,
    #[default]
    pub ban_reason: String,
    pub banned_until: Option<Timestamp>,
    pub banned_at: Option<Timestamp>,
    /// Set when Telegram reports the user blocked/deactivated the bot
    /// (403 during a broadcast) — excluded from future audiences.
    #[default]
    pub bot_blocked: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TelegramProfile {
    pub fn display_name(&self) -> String {
        if !self.username.is_empty() {
            return format!("@{}", self.username.trim_start_matches('@'));
        }
        if !self.first_name.is_empty() {
            return self.first_name.clone();
        }
        format!("tg:{}", self.telegram_id)
    }

    pub fn is_permanently_banned(&self) -> bool {
        self.is_banned && self.banned_until.is_none()
    }

    pub fn is_suspended(&self, now: Timestamp) -> bool {
        self.is_banned && self.banned_until.is_some_and(|until| until > now)
    }

    pub fn ban_status_display(&self, now: Timestamp) -> String {
        if !self.is_banned {
            return "Active".to_string();
        }
        if self.is_permanently_banned() {
            return "Banned".to_string();
        }
        if self.is_suspended(now) {
            return format!("Suspended until {}", self.banned_until.unwrap());
        }
        "Expired".to_string()
    }
}

#[model]
pub struct BotStartMessage {
    pub id: i64,
    pub message_text: String,
    #[default]
    pub button_text: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl BotStartMessage {
    pub fn default_text() -> &'static str {
        "Welcome to MetaIncomeHub! 🚀\n\nEarn money by completing simple tasks and submitting your work."
    }
}

/// Webhook dedup store (audit B-M13): one row per Telegram
/// `update_id` the webhook has claimed. `completed_at` is stamped
/// only after the update processed successfully; a claim without it
/// is either still in flight or was abandoned by a crash (stale
/// claims are taken over by a later redelivery).
#[model]
pub struct ProcessedTelegramUpdate {
    pub id: i64,
    pub update_id: i64,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
