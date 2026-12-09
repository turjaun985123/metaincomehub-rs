//! Bot admin flow (live-only feature): `/admin` login against admin-panel
//! credentials, DB-backed bot admin sessions, and `/broadcast` with an
//! explicit confirm step. Called from the coins webhook; returns `true`
//! when the update was an admin command/callback.

use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde_json::json;

use crate::jobs::send_broadcast::SendBroadcast;
use crate::models::{BotAdminSession, Broadcast, User};
use crate::services::{broadcast, telegram};

/// The evidenced live reply to a bare `/admin` (user screenshot, 2026-12-08).
pub const ADMIN_LOGIN_INSTRUCTIONS: &str = "🔐 Admin Login — Use the format: /admin username password — Replace `username` and `password` with your admin panel credentials.";

const SESSION_HOURS: i64 = 12;

/// Audit S-F2/B-H6: failed `/admin` logins are throttled per Telegram
/// ID — 5 failures inside 15 minutes lock further attempts (even with
/// the correct password) until the window passes; a successful login
/// clears the counter. The framework cache was considered, but the
/// app's cache store is database-backed and this counter is a
/// single-instance, best-effort guard, so an in-process map is used
/// (documented in PARITY.md).
const ADMIN_MAX_FAILED_ATTEMPTS: usize = 5;
const ADMIN_LOCKOUT_WINDOW: std::time::Duration = std::time::Duration::from_secs(15 * 60);

type FailedLogins = std::collections::HashMap<i64, Vec<std::time::Instant>>;

static ADMIN_FAILED_LOGINS: std::sync::LazyLock<std::sync::Mutex<FailedLogins>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

fn admin_login_locked_out(telegram_id: i64) -> bool {
    let mut attempts = ADMIN_FAILED_LOGINS.lock().unwrap_or_else(|p| p.into_inner());
    let entry = attempts.entry(telegram_id).or_default();
    entry.retain(|at| at.elapsed() < ADMIN_LOCKOUT_WINDOW);
    entry.len() >= ADMIN_MAX_FAILED_ATTEMPTS
}

fn record_admin_login_failure(telegram_id: i64) {
    let mut attempts = ADMIN_FAILED_LOGINS.lock().unwrap_or_else(|p| p.into_inner());
    let entry = attempts.entry(telegram_id).or_default();
    entry.retain(|at| at.elapsed() < ADMIN_LOCKOUT_WINDOW);
    entry.push(std::time::Instant::now());
}

fn clear_admin_login_failures(telegram_id: i64) {
    let mut attempts = ADMIN_FAILED_LOGINS.lock().unwrap_or_else(|p| p.into_inner());
    attempts.remove(&telegram_id);
}

fn now() -> Timestamp {
    laravel::now().into()
}

pub async fn valid_session(telegram_id: i64) -> laravel::Result<Option<BotAdminSession>> {
    BotAdminSession::query()
        .filter(BotAdminSession::telegram_id.eq(telegram_id))
        .filter(BotAdminSession::expires_at.gt(now()))
        .first()
        .await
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

    // Audit S-F2/B-H6: `/admin` is handled only in private chats —
    // in groups/channels the command (credentials included) is ignored
    // entirely, so passwords never land in group history via the bot.
    let is_private = message["chat"]["type"].as_str() == Some("private");
    if (text == "/admin" || text.starts_with("/admin ")) && !is_private {
        return Ok(true);
    }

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

        // Locked out after too many recent failures: refuse without
        // checking credentials at all (generic reply, same as a bad
        // login), so even the correct password waits out the window.
        if admin_login_locked_out(from_id) {
            reply(bot_token, chat_id, "❌ Invalid username or password.").await?;
            return Ok(true);
        }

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
            clear_admin_login_failures(from_id);
            if let Some(existing) = BotAdminSession::query()
                .filter(BotAdminSession::telegram_id.eq(from_id))
                .first()
                .await?
            {
                existing.delete().await?;
            }
            create!(BotAdminSession {
                telegram_id: from_id,
                user_id: user.id as i64,
                expires_at: laravel::now() + SESSION_HOURS.hours(),
            })
            .await?;
            reply(
                bot_token,
                chat_id,
                "✅ Admin login successful.\n\nSend /broadcast <message> to start a broadcast.\nSend /logout to end your admin session.",
            )
            .await?;
        } else {
            record_admin_login_failure(from_id);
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
            None,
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
