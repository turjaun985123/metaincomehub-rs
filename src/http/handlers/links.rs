//! All-links pages + the work-method thumbnail proxy. Ported from
//! `alllinks/views.py`.

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::http::Response;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::services::Telegram;
use crate::models::{AboutUsConfig, ApkLink, ChannelLink, User, WorkMethod};
use crate::services::telegram;

#[derive(Serialize)]
struct ApkView {
    id: i64,
    app_name: String,
    apk_link: String,
}

#[derive(Serialize)]
struct MethodView {
    id: i64,
    title: String,
    video_link: String,
    thumbnail_url: Option<String>,
}

#[derive(Serialize)]
struct ChannelView {
    id: i64,
    channel_name: String,
    link: String,
    icon_class: String,
}

async fn apk_views() -> laravel::Result<Vec<ApkView>> {
    let items = ApkLink::query().order_by(ApkLink::created_at.desc()).get().await?;
    Ok(items
        .iter()
        .map(|a| ApkView {
            id: a.id,
            app_name: a.app_name.clone(),
            apk_link: a.apk_link.clone(),
        })
        .collect())
}

async fn method_views() -> laravel::Result<Vec<MethodView>> {
    let items = WorkMethod::query()
        .order_by(WorkMethod::created_at.desc())
        .get()
        .await?;
    Ok(items
        .iter()
        .map(|m| MethodView {
            id: m.id,
            title: m.title.clone(),
            video_link: m.video_link.clone(),
            thumbnail_url: m.thumbnail_url(),
        })
        .collect())
}

async fn channel_views() -> laravel::Result<Vec<ChannelView>> {
    let items = ChannelLink::query()
        .order_by(ChannelLink::created_at.desc())
        .get()
        .await?;
    Ok(items
        .iter()
        .map(|c| ChannelView {
            id: c.id,
            channel_name: c.channel_name.clone(),
            link: c.link.clone(),
            icon_class: c.icon_class.clone(),
        })
        .collect())
}

/// Source `all_links`: everything on one page.
pub async fn index(_user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Links/Index",
        props! {
            apk_links => apk_views().await?,
            work_methods => method_views().await?,
            channel_links => channel_views().await?,
        },
    ))
}

pub async fn work_methods(_user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Links/WorkMethods",
        props! { work_methods => method_views().await? },
    ))
}

pub async fn apks(_user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Links/Apks",
        props! { apk_links => apk_views().await? },
    ))
}

pub async fn channels(_user: Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Links/Channels",
        props! { channel_links => channel_views().await? },
    ))
}

/// Source `about_us` (singleton config; defaults when unset).
pub async fn about_us(_user: Authenticated<User>) -> laravel::Result<Page> {
    let config = AboutUsConfig::query().order_by(AboutUsConfig::id.asc()).first().await?;
    let (title, content, icon_class) = match config {
        Some(c) => (c.title, c.content, c.icon_class),
        None => ("About Us".to_string(), String::new(), "fas fa-info-circle".to_string()),
    };
    Ok(inertia::render("Links/AboutUs", props! { title, content, icon_class }))
}

/// Source `thumbnail_proxy`: stream a WorkMethod thumbnail from Telegram
/// without exposing the bot token. No auth in the source (img tags).
pub async fn thumbnail_proxy(telegram_config: Section<Telegram>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let method = WorkMethod::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    if method.thumbnail_telegram_file_id.is_empty() {
        return Err(laravel::abort(404));
    }
    let bot_token = telegram_config.bot_token();
    if bot_token.is_empty() {
        return Err(laravel::abort(404));
    }
    let file_path = telegram::get_file_path(bot_token, &method.thumbnail_telegram_file_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let (bytes, content_type) = telegram::download_file(bot_token, &file_path)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    Ok(Response::new(bytes).with_header("content-type", content_type))
}
