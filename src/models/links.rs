use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct HomeButton {
    pub id: i64,
    pub label: String,
    pub url: String,
    #[default]
    pub order: i64,
    #[default]
    pub is_active: bool,
}

#[model]
pub struct ApkLink {
    pub id: i64,
    pub app_name: String,
    pub apk_link: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct WorkMethod {
    pub id: i64,
    pub title: String,
    pub video_link: String,
    #[default]
    pub thumbnail_telegram_file_id: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl WorkMethod {
    /// Source `thumbnail_url`: Telegram proxy when a file id is set, else the
    /// YouTube `hqdefault` thumbnail derived from the video link.
    pub fn thumbnail_url(&self) -> Option<String> {
        if !self.thumbnail_telegram_file_id.is_empty() {
            return Some(format!("/all-links/work-methods/{}/thumbnail/", self.id));
        }
        extract_youtube_id(&self.video_link).map(|id| format!("https://img.youtube.com/vi/{id}/hqdefault.jpg"))
    }
}

/// Source `extract_youtube_id`: watch / youtu.be / embed / shorts / v forms.
pub fn extract_youtube_id(url: &str) -> Option<String> {
    let markers = [
        "youtube.com/watch?v=",
        "youtu.be/",
        "youtube.com/embed/",
        "youtube.com/shorts/",
        "youtube.com/v/",
    ];
    for marker in markers {
        if let Some(pos) = url.find(marker) {
            let rest = &url[pos + marker.len()..];
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if id.len() == 11 {
                return Some(id);
            }
        }
    }
    if let Some(pos) = url.find("youtube.com/") {
        let rest = &url[pos..];
        if let Some(vpos) = rest.find("v=") {
            let rest = &rest[vpos + 2..];
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if id.len() == 11 {
                return Some(id);
            }
        }
    }
    None
}

#[model]
pub struct ChannelLink {
    pub id: i64,
    pub channel_name: String,
    pub link: String,
    #[default]
    pub icon_class: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct SocialLink {
    pub id: i64,
    pub platform: String,
    pub url: String,
    #[default]
    pub icon_class: String,
    #[default]
    pub order: i64,
    #[default]
    pub is_active: bool,
}

#[model]
pub struct TelegramRequiredConfig {
    pub id: i64,
    #[default]
    pub bot_link: String,
}

#[model]
pub struct AboutUsConfig {
    pub id: i64,
    #[default]
    pub title: String,
    #[default]
    pub content: String,
    #[default]
    pub icon_class: String,
}

// ── Cached site chrome (deep-analysis F2/F7) ────────────────────────
//
// Social links, home buttons and the Telegram-gate bot link change
// only through the admin Configs CRUD, yet were queried on every page
// load (social links on EVERY Inertia response). They are cached for
// an hour and forgotten explicitly by the Configs handlers that mutate
// them, so an admin edit is visible on the very next request; the TTL
// only bounds staleness if a forget is ever missed. With the
// single-server `memory` cache store this is an in-process hit; the
// worker never reads these keys.

pub const SOCIAL_LINKS_CACHE_KEY: &str = "site:social-links";
pub const HOME_BUTTONS_CACHE_KEY: &str = "site:home-buttons";
pub const BOT_LINK_CACHE_KEY: &str = "site:bot-link";

/// Active social links as the shared Inertia prop renders them.
pub async fn cached_social_links() -> laravel::Result<Vec<serde_json::Value>> {
    use laravel::time::ToSpan;
    laravel::cache::remember(SOCIAL_LINKS_CACHE_KEY, 1.hour(), async || {
        let socials = SocialLink::query()
            .filter(SocialLink::is_active.eq(true))
            .order_by(SocialLink::order.asc())
            .get()
            .await?;
        Ok(socials
            .iter()
            .map(|link| {
                serde_json::json!({
                    "platform": link.platform,
                    "url": link.url,
                    "icon_class": link.icon_class,
                })
            })
            .collect::<Vec<_>>())
    })
    .await
}

/// Active home buttons as the Home page prop renders them (same JSON
/// shape the model serialised to before caching).
pub async fn cached_home_buttons() -> laravel::Result<Vec<serde_json::Value>> {
    use laravel::time::ToSpan;
    laravel::cache::remember(HOME_BUTTONS_CACHE_KEY, 1.hour(), async || {
        let buttons = HomeButton::query()
            .filter(HomeButton::is_active.eq(true))
            .order_by(HomeButton::order.asc())
            .get()
            .await?;
        Ok(buttons
            .iter()
            .map(|button| {
                serde_json::json!({
                    "id": button.id,
                    "label": button.label,
                    "url": button.url,
                    "order": button.order,
                    "is_active": button.is_active,
                })
            })
            .collect::<Vec<_>>())
    })
    .await
}

/// The Telegram-gate bot link (singleton config, source default when
/// unset).
pub async fn cached_bot_link() -> laravel::Result<String> {
    use laravel::time::ToSpan;
    laravel::cache::remember(BOT_LINK_CACHE_KEY, 1.hour(), async || {
        Ok(TelegramRequiredConfig::query()
            .first()
            .await?
            .map(|config| config.bot_link)
            .unwrap_or_else(|| "https://t.me/".to_string()))
    })
    .await
}

/// Drop a cached site-chrome entry after an admin Configs mutation.
/// Best-effort: a cache failure must never fail the admin's save (the
/// one-hour TTL still bounds staleness).
pub async fn forget_site_cache(key: &str) {
    let _ = laravel::cache::forget(key).await;
}
