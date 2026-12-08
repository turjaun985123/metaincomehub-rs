//! Bot admin flow (live-only feature): `/admin` login against admin-panel
//! credentials, DB-backed bot admin sessions, and `/broadcast` with an
//! explicit confirm step. Called from the coins webhook; returns `true`
//! when the update was an admin command/callback.

use laravel::model::{create, update};
use laravel::queue::Queueable;
use laravel::time::{Timestamp, ToSpan};
use serde_json::json;

use crate::jobs::send_broadcast::SendBroadcast;
use crate::models::{BotAdminSession, Broadcast, User};
use crate::services::{broadcast, telegram};

/// The evidenced live reply to a bare `/admin` (user screenshot, 2026-12-08).
pub const ADMIN_LOGIN_INSTRUCTIONS: &str = "🔐 Admin Login — Use the format: /admin username password — Replace `username` and `password` with your admin panel credentials.";

const SESSION_HOURS: i64 = 12;

fn now() -> Timestamp {
    laravel::now().into()
}

pub async fn valid_session(telegram_id: i64) -> laravel::Result<Option<BotAdminSession>> {
    Ok(BotAdminSession::query()
        .filter(BotAdminSession::telegram_id.eq(telegram_id))
        .filter(BotAdminSession::expires_at.gt(now()))
        .first()
        .await?)
}

async fn reply(bot_token: &str, chat_id: i64, text: &str) -> laravel::Result<()> {
    telegram::send_message_plain(bot_token, chat_id, text, None).await?;
    Ok(())
}

/// Handle a webhook message. Returns true when it was an admin command
/// (the caller then skips the default /start behaviour).
pub async fn handle_message(bot_token: &str, message: &serde_json::Value) -> laravel::Result<bool> {
    let text = message["text"].as_str().unwrap_or_default().trim();
    let Some(chat_id) = message["chat"]["id"].as_i64() else {
        return Ok(false);
    };
    let from_id = message["from"]["id"].as_i64().unwrap_or(chat_id);

    if text == "/admin" {
        telegram::bot_api(
            bot_token,
            "sendMessage",
            json!({ "chat_id": chat_id, "text": ADMIN_LOGIN_INSTRUCTIONS, "parse_mode": "Markdown" }),
        )
        .await?;
        return Ok(true);
    }

    if let Some(rest) = text.strip_prefix("/admin ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() < 2 {
            telegram::bot_api(
                bot_token,
                "sendMessage",
                json!({ "chat_id": chat_id, "text": ADMIN_LOGIN_INSTRUCTIONS, "parse_mode": "Markdown" }),
            )
            .await?;
            return Ok(true);
        }
        let (username, password) = (parts[0], parts[1..].join(" "));

        let user = User::query()
            .filter(User::email.eq(username.to_string()))
            .first()
            .await?
            .or(User::query()
                .filter(User::name.eq(username.to_string()))
                .first()
                .await?);

        let authenticated = match &user {
            Some(user) if user.is_admin => laravel::hash::check(&password, &user.password).await,
            _ => false,
        };

        if let (Some(user), true) = (user, authenticated) {
            if let Some(existing) = BotAdminSession::query()
                .filter(BotAdminSession::telegram_id.eq(from_id))
                .first()
                .await?
            {
                existing.delete().await?;
            }
            create!(BotAdminSession {
                telegram_id: from_id,
                user_id: user.id,
                expires_at: (laravel::now() + SESSION_HOURS.hours()).into(),
            })
            .await?;
            reply(
                bot_token,
                chat_id,
                "✅ Admin login successful.\n\nSend /broadcast <message> to start a broadcast.\nSend /logout to end your admin session.",
            )
            .await?;
        } else {
            reply(bot_token, chat_id, "❌ Invalid username or password.").await?;
        }
        return Ok(true);
    }

    if text == "/logout" {
        if let Some(session) = valid_session(from_id).await? {
            session.delete().await?;
            reply(bot_token, chat_id, "👋 Admin session ended.").await?;
            return Ok(true);
        }
        return Ok(false);
    }

    if text == "/broadcast" || text.starts_with("/broadcast ") {
        let Some(session) = valid_session(from_id).await? else {
            reply(
                bot_token,
                chat_id,
                "🔐 Admin login required. Use the format: /admin username password",
            )
            .await?;
            return Ok(true);
        };
        let body = text.strip_prefix("/broadcast").unwrap_or_default().trim();
        if body.is_empty() {
            reply(bot_token, chat_id, "Usage: /broadcast <message>").await?;
            return Ok(true);
        }
        let created = broadcast::create_broadcast(
            Some(session.user_id),
            from_id,
            body,
            Broadcast::STATUS_AWAITING_CONFIRMATION,
        )
        .await?;
        let keyboard = json!({
            "inline_keyboard": [[
                { "text": "✅ Send", "callback_data": format!("bcast_go:{}", created.id) },
                { "text": "❌ Cancel", "callback_data": format!("bcast_no:{}", created.id) },
            ]]
        });
        telegram::send_message_plain(
            bot_token,
            chat_id,
            &format!(
                "📣 Broadcast preview\n\n{body}\n\nAudience: {} users\nStatus: waiting for your confirmation",
                created.total_count
            ),
            Some(keyboard),
        )
        .await?;
        return Ok(true);
    }

    Ok(false)
}

/// Handle a webhook callback query. Returns true for `bcast_go:` /
/// `bcast_no:` callbacks.
pub async fn handle_callback(bot_token: &str, callback: &serde_json::Value) -> laravel::Result<bool> {
    let cb_data = callback["data"].as_str().unwrap_or_default();
    let action = if cb_data.starts_with("bcast_go:") {
        "go"
    } else if cb_data.starts_with("bcast_no:") {
        "no"
    } else {
        return Ok(false);
    };

    let callback_id = callback["id"].as_str().unwrap_or_default();
    let chat_id = callback["message"]["chat"]["id"].as_i64().unwrap_or_default();
    let message_id = callback["message"]["message_id"].as_i64().unwrap_or_default();
    let clicker = callback["from"]["id"].as_i64().unwrap_or_default();
    let id: i64 = cb_data
        .split_once(':')
        .map(|(_, rest)| rest)
        .unwrap_or_default()
        .parse()
        .unwrap_or(0);

    let Some(mut target) = Broadcast::find(id).await? else {
        telegram::answer_callback(bot_token, callback_id, "Broadcast not found.").await?;
        return Ok(true);
    };

    let allowed = target.status == Broadcast::STATUS_AWAITING_CONFIRMATION
        && target.sender_telegram_id == clicker
        && valid_session(clicker).await?.is_some();
    if !allowed {
        telegram::answer_callback(bot_token, callback_id, "Not allowed, or already handled.").await?;
        return Ok(true);
    }

    if action == "go" {
        update!(target {
            status: Broadcast::STATUS_QUEUED.to_string(),
        })
        .await?;
        SendBroadcast {
            broadcast_id: target.id,
        }
        .dispatch()
        .await?;
        telegram::answer_callback(bot_token, callback_id, "📣 Broadcast queued — sending started.").await?;
        telegram::edit_message_text(
            bot_token,
            chat_id,
            message_id,
            &format!(
                "📣 Broadcast #{} queued for {} users.\n\n{}",
                target.id, target.total_count, target.text
            ),
            None,
        )
        .await?;
    } else {
        update!(target {
            status: Broadcast::STATUS_CANCELLED.to_string(),
        })
        .await?;
        telegram::answer_callback(bot_token, callback_id, "Broadcast cancelled.").await?;
        telegram::edit_message_text(bot_token, chat_id, message_id, "❌ Broadcast cancelled.", None).await?;
    }

    Ok(true)
}
