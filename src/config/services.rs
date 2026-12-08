use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// Telegram Bot API settings. All values come from `.env` only — the source
/// read them from Django settings backed by the same environment variables,
/// and no literal token exists in either codebase.
#[derive(Debug, Clone, Section)]
pub struct Telegram {
    #[env("TELEGRAM_BOT_TOKEN")]
    pub bot_token: Option<String>,
    #[env("TELEGRAM_WEBHOOK_SECRET")]
    pub webhook_secret: Option<String>,
    #[env("TELEGRAM_GROUP_CHAT_ID")]
    pub group_chat_id: Option<String>,
    #[env("TELEGRAM_GROUP_CHAT_ID2")]
    pub group_chat_id2: Option<String>,
}

impl Telegram {
    pub fn bot_token(&self) -> &str {
        self.bot_token.as_deref().unwrap_or("")
    }

    pub fn configured(&self) -> bool {
        !self.bot_token().is_empty()
    }
}
