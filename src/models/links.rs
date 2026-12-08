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
        extract_youtube_id(&self.video_link)
            .map(|id| format!("https://img.youtube.com/vi/{id}/hqdefault.jpg"))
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
