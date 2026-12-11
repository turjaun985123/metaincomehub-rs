//! Custom admin — singleton configs and the simple link/method CRUDs,
//! plus ProcessedReport records (in the zip these are created manually
//! in the admin after a report run — the history page reads them).

use laravel::auth::Authenticated;
use laravel::http::Response;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::admin_instagram::require_admin;
use crate::models::{
    AboutUsConfig, ApkLink, BOT_LINK_CACHE_KEY, BotStartMessage, ChannelLink, GlobalPaymentMethod,
    HOME_BUTTONS_CACHE_KEY, HomeButton, ProcessedReport, SOCIAL_LINKS_CACHE_KEY, SocialLink, SubmissionSession,
    TelegramRequiredConfig, User, WorkMethod, forget_site_cache,
};

/// Configs landing → the first group (workstream I: the old single
/// endless page is split into focused group pages).
pub async fn configs_index(user: Authenticated<User>) -> laravel::Result<Response> {
    require_admin(&user)?;
    Ok(Redirect::to("/admin/configs/bot/").into_response())
}

/// Group: Bot & Messages — the bot start message.
pub async fn configs_bot(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let start = BotStartMessage::query()
        .order_by(BotStartMessage::id.asc())
        .first()
        .await?;
    Ok(inertia::render(
        "Admin/Configs",
        props! {
            group => "bot",
            start_message => json!({
                "message_text": start.as_ref().map(|s| s.message_text.clone()).unwrap_or_else(|| BotStartMessage::default_text().to_string()),
                "button_text": start.as_ref().map(|s| s.button_text.clone()).unwrap_or_else(|| "Open MetaIncomeHub".to_string()),
            }),
        },
    ))
}

/// Group: Telegram Gate — the telegram-required config.
pub async fn configs_gate(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let required = TelegramRequiredConfig::query()
        .order_by(TelegramRequiredConfig::id.asc())
        .first()
        .await?;
    Ok(inertia::render(
        "Admin/Configs",
        props! {
            group => "gate",
            required_config => json!({
                "bot_link": required.as_ref().map(|c| c.bot_link.clone()).unwrap_or_else(|| "https://t.me/".to_string()),
            }),
        },
    ))
}

/// Group: About & Home — about-us config + home buttons.
pub async fn configs_about(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let about = AboutUsConfig::query().order_by(AboutUsConfig::id.asc()).first().await?;
    let buttons = HomeButton::query().order_by(HomeButton::order.asc()).get().await?;
    Ok(inertia::render(
        "Admin/Configs",
        props! {
            group => "about",
            about_config => json!({
                "title": about.as_ref().map(|c| c.title.clone()).unwrap_or_default(),
                "content": about.as_ref().map(|c| c.content.clone()).unwrap_or_default(),
                "icon_class": about.as_ref().map(|c| c.icon_class.clone()).unwrap_or_default(),
            }),
            home_buttons => buttons.iter().map(|b| json!({ "id": b.id, "label": b.label, "url": b.url, "order": b.order, "is_active": b.is_active })).collect::<Vec<_>>(),
        },
    ))
}

/// Group: Links — APK links, channel links, social links.
pub async fn configs_links(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let apks = ApkLink::query().order_by(ApkLink::created_at.desc()).get().await?;
    let channels = ChannelLink::query()
        .order_by(ChannelLink::created_at.desc())
        .get()
        .await?;
    let socials = SocialLink::query().order_by(SocialLink::order.asc()).get().await?;
    Ok(inertia::render(
        "Admin/Configs",
        props! {
            group => "links",
            apk_links => apks.iter().map(|a| json!({ "id": a.id, "app_name": a.app_name, "apk_link": a.apk_link })).collect::<Vec<_>>(),
            channel_links => channels.iter().map(|c| json!({ "id": c.id, "channel_name": c.channel_name, "link": c.link, "icon_class": c.icon_class })).collect::<Vec<_>>(),
            social_links => socials.iter().map(|s| json!({ "id": s.id, "platform": s.platform, "url": s.url, "icon_class": s.icon_class, "order": s.order, "is_active": s.is_active })).collect::<Vec<_>>(),
        },
    ))
}

/// Group: Work Methods — work methods only (payment methods split
/// into their own group, user order 2026-12-09).
pub async fn configs_methods(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let methods = WorkMethod::query()
        .order_by(WorkMethod::created_at.desc())
        .get()
        .await?;
    Ok(inertia::render(
        "Admin/Configs",
        props! {
            group => "methods",
            work_methods => methods.iter().map(|m| json!({ "id": m.id, "title": m.title, "video_link": m.video_link, "thumbnail_telegram_file_id": m.thumbnail_telegram_file_id })).collect::<Vec<_>>(),
        },
    ))
}

/// Group: Payment Methods — global payment methods only.
pub async fn configs_payments(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let globals = GlobalPaymentMethod::query()
        .order_by(GlobalPaymentMethod::name.asc())
        .get()
        .await?;
    Ok(inertia::render(
        "Admin/Configs",
        props! {
            group => "payments",
            global_methods => globals.iter().map(|g| json!({ "id": g.id, "name": g.name, "description": g.description, "is_active": g.is_active })).collect::<Vec<_>>(),
        },
    ))
}

/// Group: Reports — processed-report marks (kept as its own group; the
/// five user-named groups do not cover it and no feature is dropped).
pub async fn configs_reports(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let reports = ProcessedReport::query()
        .order_by(ProcessedReport::id.desc())
        .limit(20)
        .get()
        .await?;
    let sessions = SubmissionSession::query().get().await?;
    Ok(inertia::render(
        "Admin/Configs",
        props! {
            group => "reports",
            reports => reports.iter().map(|r| json!({
                "id": r.id,
                "session_title": sessions.iter().find(|s| s.id == r.session_id).map(|s| s.title.clone()).unwrap_or_default(),
                "target_date": r.target_date.to_string(),
                "ok_list_file_name": r.ok_list_file_name,
                "total_ok_usernames": r.total_ok_usernames,
            })).collect::<Vec<_>>(),
            sessions => sessions.iter().map(|s| json!({ "id": s.id, "title": s.title })).collect::<Vec<_>>(),
        },
    ))
}

#[laravel::input]
pub struct StartMessageInput {
    pub message_text: Option<String>,
    pub button_text: Option<String>,
}

pub async fn start_message_save(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: StartMessageInput = request.parse()?;
    let text = input.message_text.unwrap_or_default();
    let button = input
        .button_text
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Open MetaIncomeHub".to_string());
    if let Some(mut existing) = BotStartMessage::query()
        .order_by(BotStartMessage::id.asc())
        .first()
        .await?
    {
        update!(existing {
            message_text: text,
            button_text: button,
        })
        .await?;
    } else {
        create!(BotStartMessage {
            message_text: text,
            button_text: button,
        })
        .await?;
    }
    inertia::flash("status", "Bot start message saved.")?;
    Ok(Redirect::to("/admin/configs/bot/").into_response())
}

#[laravel::input]
pub struct RequiredConfigInput {
    pub bot_link: Option<String>,
}

pub async fn required_config_save(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: RequiredConfigInput = request.parse()?;
    let bot_link = input.bot_link.unwrap_or_default();
    if let Some(mut existing) = TelegramRequiredConfig::query()
        .order_by(TelegramRequiredConfig::id.asc())
        .first()
        .await?
    {
        update!(existing { bot_link }).await?;
    } else {
        create!(TelegramRequiredConfig { bot_link }).await?;
    }
    forget_site_cache(BOT_LINK_CACHE_KEY).await;
    inertia::flash("status", "Telegram gate config saved.")?;
    Ok(Redirect::to("/admin/configs/gate/").into_response())
}

#[laravel::input]
pub struct AboutConfigInput {
    pub title: Option<String>,
    pub content: Option<String>,
    pub icon_class: Option<String>,
}

pub async fn about_config_save(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: AboutConfigInput = request.parse()?;
    let (title, content, icon_class) = (
        input.title.unwrap_or_default(),
        input.content.unwrap_or_default(),
        input.icon_class.unwrap_or_default(),
    );
    if let Some(mut existing) = AboutUsConfig::query().order_by(AboutUsConfig::id.asc()).first().await? {
        update!(existing {
            title,
            content,
            icon_class
        })
        .await?;
    } else {
        create!(AboutUsConfig {
            title,
            content,
            icon_class
        })
        .await?;
    }
    inertia::flash("status", "About Us config saved.")?;
    Ok(Redirect::to("/admin/configs/about/").into_response())
}

// ── Simple CRUD rows (create + delete; fields posted as a form) ──────

#[laravel::input]
pub struct RowInput {
    pub f1: Option<String>,
    pub f2: Option<String>,
    pub f3: Option<String>,
    pub f4: Option<String>,
}

fn field(input: &RowInput, which: u8) -> String {
    match which {
        1 => input.f1.clone().unwrap_or_default().trim().to_string(),
        2 => input.f2.clone().unwrap_or_default().trim().to_string(),
        3 => input.f3.clone().unwrap_or_default().trim().to_string(),
        _ => input.f4.clone().unwrap_or_default().trim().to_string(),
    }
}

fn back_to(group: &str) -> Response {
    Redirect::to(format!("/admin/configs/{group}/")).into_response()
}

pub async fn home_button_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: RowInput = request.parse()?;
    create!(HomeButton {
        label: field(&input, 1),
        url: field(&input, 2),
        order: field(&input, 3).parse().unwrap_or(0),
        is_active: true,
    })
    .await?;
    forget_site_cache(HOME_BUTTONS_CACHE_KEY).await;
    Ok(back_to("about"))
}

pub async fn home_button_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    if let Some(row) = HomeButton::find(id).await? {
        row.delete().await?;
    }
    forget_site_cache(HOME_BUTTONS_CACHE_KEY).await;
    Ok(back_to("about"))
}

pub async fn global_method_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: RowInput = request.parse()?;
    create!(GlobalPaymentMethod {
        name: field(&input, 1),
        description: field(&input, 2),
        is_active: true,
    })
    .await?;
    Ok(back_to("payments"))
}

pub async fn global_method_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    if let Some(row) = GlobalPaymentMethod::find(id).await? {
        row.delete().await?;
    }
    Ok(back_to("payments"))
}

pub async fn apk_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: RowInput = request.parse()?;
    create!(ApkLink {
        app_name: field(&input, 1),
        apk_link: field(&input, 2),
    })
    .await?;
    Ok(back_to("links"))
}

pub async fn apk_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    if let Some(row) = ApkLink::find(id).await? {
        row.delete().await?;
    }
    Ok(back_to("links"))
}

pub async fn work_method_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: RowInput = request.parse()?;
    create!(WorkMethod {
        title: field(&input, 1),
        video_link: field(&input, 2),
        thumbnail_telegram_file_id: field(&input, 3),
    })
    .await?;
    Ok(back_to("methods"))
}

pub async fn work_method_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    if let Some(row) = WorkMethod::find(id).await? {
        row.delete().await?;
    }
    Ok(back_to("methods"))
}

pub async fn channel_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: RowInput = request.parse()?;
    create!(ChannelLink {
        channel_name: field(&input, 1),
        link: field(&input, 2),
        icon_class: {
            let v = field(&input, 3);
            if v.is_empty() { "fab fa-telegram".to_string() } else { v }
        },
    })
    .await?;
    Ok(back_to("links"))
}

pub async fn channel_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    if let Some(row) = ChannelLink::find(id).await? {
        row.delete().await?;
    }
    Ok(back_to("links"))
}

pub async fn social_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: RowInput = request.parse()?;
    create!(SocialLink {
        platform: field(&input, 1),
        url: field(&input, 2),
        icon_class: field(&input, 3),
        order: field(&input, 4).parse().unwrap_or(0),
        is_active: true,
    })
    .await?;
    forget_site_cache(SOCIAL_LINKS_CACHE_KEY).await;
    Ok(back_to("links"))
}

pub async fn social_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    if let Some(row) = SocialLink::find(id).await? {
        row.delete().await?;
    }
    forget_site_cache(SOCIAL_LINKS_CACHE_KEY).await;
    Ok(back_to("links"))
}

#[laravel::input]
pub struct ReportMarkInput {
    pub session_id: Option<String>,
    pub target_date: Option<String>,
    pub ok_list_file_name: Option<String>,
    pub total_ok_usernames: Option<String>,
}

/// Manual ProcessedReport creation (the zip's Django-admin path).
pub async fn report_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: ReportMarkInput = request.parse()?;
    let session_id: i64 = input.session_id.as_deref().and_then(|v| v.parse().ok()).unwrap_or(0);
    let target_date: laravel::time::civil::Date = input
        .target_date
        .as_deref()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| laravel::now().date());
    if session_id > 0 {
        create!(ProcessedReport {
            session_id,
            target_date,
            ok_list_file_name: input.ok_list_file_name.unwrap_or_default(),
            total_ok_usernames: input
                .total_ok_usernames
                .as_deref()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
        })
        .await?;
    }
    Ok(back_to("reports"))
}

pub async fn report_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    if let Some(row) = ProcessedReport::find(id).await? {
        row.delete().await?;
    }
    Ok(back_to("reports"))
}
