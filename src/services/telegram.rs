//! Telegram WebApp auth + Bot API, ported from `telegram_auth/auth_utils.py`,
//! `coins/telegram_bot.py` and `coins/telegram_webhook.py` (source behaviour).

use hmac::{Hmac, Mac};
use laravel::http::{IntoResponse, Response, Streamed, client};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::stream::TryStreamExt;
use laravel::time::{Dates, ToSpan};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::models::{BotStartMessage, ProcessedTelegramUpdate, TelegramProfile, User};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Deserialize)]
pub struct TelegramUserData {
    pub id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    #[serde(default)]
    pub language_code: String,
    #[serde(default)]
    pub is_premium: bool,
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Source `verify_init_data`: HMAC chain with the `WebAppData` secret,
/// `auth_date` must be within 24h. Returns the Telegram user on success.
pub fn verify_init_data(init_data: &str, bot_token: &str, now_unix: i64) -> Option<TelegramUserData> {
    if bot_token.is_empty() || init_data.is_empty() {
        return None;
    }

    let mut pairs: Vec<(String, String)> = init_data
        .split('&')
        .filter_map(|part| {
            let (k, v) = part.split_once('=')?;
            Some((url_decode(k), url_decode(v)))
        })
        .collect();

    let hash_pos = pairs.iter().position(|(k, _)| k == "hash")?;
    let received_hash = pairs.remove(hash_pos).1;

    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    let data_check_string = pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut secret_mac = HmacSha256::new_from_slice(b"WebAppData").ok()?;
    secret_mac.update(bot_token.as_bytes());
    let secret_key = secret_mac.finalize().into_bytes();

    let mut mac = HmacSha256::new_from_slice(&secret_key).ok()?;
    mac.update(data_check_string.as_bytes());
    let expected = hex_decode(&received_hash)?;
    if mac.verify_slice(&expected).is_err() {
        return None;
    }

    let auth_date: i64 = pairs
        .iter()
        .find(|(k, _)| k == "auth_date")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    if now_unix - auth_date > 86_400 {
        return None;
    }

    let user_json = pairs.iter().find(|(k, _)| k == "user")?.1.clone();
    serde_json::from_str(&user_json).ok()
}

/// Source `get_or_create_telegram_user`: Django user `tg_<id>` with an
/// unusable password maps to a framework user with the synthetic email
/// `tg_<id>@telegram.local` and a random (never used) password.
///
/// Audit B-M10: first contact can race itself (Mini App login and
/// /start at the same moment). Creation now runs in one transaction
/// (no orphan user row if the profile insert loses), a pre-existing
/// orphan `tg_<id>` user is adopted instead of colliding with it, and
/// a unique-constraint loser re-reads the winner's profile instead of
/// returning a 500.
pub async fn get_or_create_telegram_user(data: &TelegramUserData) -> laravel::Result<(User, TelegramProfile, bool)> {
    if let Some(profile) = find_profile(data.id).await? {
        return refresh_existing_profile(data, profile).await;
    }

    let name = if !data.first_name.is_empty() {
        format!("{} {}", data.first_name, data.last_name).trim().to_string()
    } else if !data.username.is_empty() {
        data.username.clone()
    } else {
        format!("tg:{}", data.id)
    };
    let email = format!("tg_{}@telegram.local", data.id);

    let created = laravel::db::transaction_with_attempts(3, async |_tx| {
        // Re-check inside the transaction: a concurrent first contact
        // may have committed while this request was on its way here.
        if let Some(profile) = find_profile(data.id).await? {
            let user = User::find(profile.user_id as u64)
                .await?
                .ok_or_else(|| laravel::Error::msg("telegram profile without user"))?;
            return Ok((user, profile, false));
        }
        // Adopt an orphan synthetic user (left by the pre-fix race)
        // rather than failing on its unique email forever.
        let user = match User::query().filter(User::email.eq(email.clone())).first().await? {
            Some(user) => user,
            None => {
                create!(User {
                    name: name.clone(),
                    email: email.clone(),
                    password: laravel::str::random(48),
                })
                .await?
            }
        };
        let profile = create!(TelegramProfile {
            user_id: user.id as i64,
            telegram_id: data.id,
            username: data.username.clone(),
            first_name: data.first_name.clone(),
            last_name: data.last_name.clone(),
            language_code: data.language_code.clone(),
            is_premium: data.is_premium,
        })
        .await?;
        Ok((user, profile, true))
    })
    .await;

    match created {
        Ok(result) => Ok(result),
        Err(error) if laravel::db::is_unique_violation(&error) => {
            // Lost the race: the winner's rows are committed (a unique
            // violation only surfaces once the competing transaction
            // settles), so answer with the winner instead of a 500.
            match find_profile(data.id).await? {
                Some(profile) => refresh_existing_profile(data, profile).await,
                None => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

async fn find_profile(telegram_id: i64) -> laravel::Result<Option<TelegramProfile>> {
    TelegramProfile::query()
        .filter(TelegramProfile::telegram_id.eq(telegram_id))
        .first()
        .await
}

async fn refresh_existing_profile(
    data: &TelegramUserData,
    profile: TelegramProfile,
) -> laravel::Result<(User, TelegramProfile, bool)> {
    let user = User::find(profile.user_id as u64)
        .await?
        .ok_or_else(|| laravel::Error::msg("telegram profile without user"))?;

    let mut profile = profile;
    // Interacting with the bot (WebApp login or /start) proves the user
    // is not blocking it, so a stale `bot_blocked` flag is cleared and
    // broadcasts reach them again. Ban fields are never touched here —
    // a banned user stays banned.
    let changed = profile.username != data.username
        || profile.first_name != data.first_name
        || profile.last_name != data.last_name
        || profile.language_code != data.language_code
        || profile.is_premium != data.is_premium
        || profile.bot_blocked;
    if changed {
        update!(profile {
            username: data.username.clone(),
            first_name: data.first_name.clone(),
            last_name: data.last_name.clone(),
            language_code: data.language_code.clone(),
            is_premium: data.is_premium,
            bot_blocked: false,
        })
        .await?;
        profile.bot_blocked = false;
    }
    Ok((user, profile, false))
}

/// User-ordered deviation (2026-12-09, see PARITY.md): the source's
/// `/start` only sent the welcome message and profiles were created solely
/// by WebApp login; the user ordered `/start` to also register the sender,
/// so anyone who starts the bot joins the broadcast audience. Only a
/// private-chat `/start` (optionally with a payload, e.g. `/start ref123`)
/// registers, using the same upsert as tg-login. Returns the upsert result,
/// or `None` when the message is not a registrable `/start`.
pub async fn register_bot_start(message: &serde_json::Value) -> laravel::Result<Option<(User, TelegramProfile, bool)>> {
    if message["chat"]["type"].as_str() != Some("private") {
        return Ok(None);
    }
    let text = message["text"].as_str().unwrap_or_default().trim();
    let command = text.split_whitespace().next().unwrap_or_default();
    let command = command.split('@').next().unwrap_or_default();
    if command != "/start" {
        return Ok(None);
    }
    let from = &message["from"];
    let Some(id) = from["id"].as_i64() else {
        return Ok(None);
    };
    let data = TelegramUserData {
        id,
        username: from["username"].as_str().unwrap_or_default().to_string(),
        first_name: from["first_name"].as_str().unwrap_or_default().to_string(),
        last_name: from["last_name"].as_str().unwrap_or_default().to_string(),
        language_code: from["language_code"].as_str().unwrap_or_default().to_string(),
        is_premium: from["is_premium"].as_bool().unwrap_or(false),
    };
    get_or_create_telegram_user(&data).await.map(Some)
}

/// Bot API base call (JSON). Returns the decoded `result` on `ok: true`.
pub async fn bot_api(
    bot_token: &str,
    method: &str,
    payload: serde_json::Value,
) -> laravel::Result<Option<serde_json::Value>> {
    if bot_token.is_empty() {
        return Ok(None);
    }
    let url = format!("https://api.telegram.org/bot{bot_token}/{method}");
    let response = client::post(&url).json(payload).await?;
    let status = response.status();
    let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
    if body["ok"].as_bool() == Some(true) {
        return Ok(Some(body["result"].clone()));
    }
    // Workstream K (user's main rule): Telegram failures must NEVER be
    // silent — log the API error body (method + status + description;
    // the bot token is never logged) before the caller sees `None`.
    tracing::error!(
        method,
        status = status.as_u16(),
        error = %body,
        "telegram bot api call failed"
    );
    Ok(None)
}

/// Like [`bot_api`], but returns the full response body so the caller
/// can react to a specific Telegram error (`bot_api` collapses every
/// API error to `None`). Failures are logged exactly as in `bot_api`.
/// An empty token yields `Null` without any call.
pub async fn bot_api_response(
    bot_token: &str,
    method: &str,
    payload: serde_json::Value,
) -> laravel::Result<serde_json::Value> {
    if bot_token.is_empty() {
        return Ok(serde_json::Value::Null);
    }
    let url = format!("https://api.telegram.org/bot{bot_token}/{method}");
    let response = client::post(&url).json(payload).await?;
    let status = response.status();
    let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
    if body["ok"].as_bool() != Some(true) {
        tracing::error!(
            method,
            status = status.as_u16(),
            error = %body,
            "telegram bot api call failed"
        );
    }
    Ok(body)
}

pub async fn send_message(
    bot_token: &str,
    chat_id: serde_json::Value,
    text: &str,
    reply_markup: Option<serde_json::Value>,
) -> laravel::Result<Option<serde_json::Value>> {
    let mut payload = serde_json::json!({
        "chat_id": chat_id,
        "text": text,
        "parse_mode": "MarkdownV2",
    });
    if let Some(markup) = reply_markup {
        payload["reply_markup"] = markup;
    }
    bot_api(bot_token, "sendMessage", payload).await
}

/// Source `send_start_message`: the singleton BotStartMessage with the
/// Mini App button; falls back to model defaults when no row exists yet.
/// The source hard-codes the WebApp URL; we use the configured
/// `APP_URL` instead.
///
/// Formatting (user order 2026-12-09 — "Bot message-eo puro style diye
/// dao"): the source escaped the text with `_escape_mdv2`, which let
/// only `*bold*` and code blocks through. The configured message now
/// goes through the SAME full converter as broadcasts
/// (`services::telegram_format`: `**bold**`, `_italic_`, `__underline__`,
/// `~~strike~~`, `||spoiler||`, `` `code` ``, links), and — exactly as
/// broadcasts do — if Telegram still rejects the entities, the message
/// is resent as PLAIN text so formatting never costs the /start reply.
pub async fn send_start_message(bot_token: &str, chat_id: i64) -> laravel::Result<()> {
    let stored = BotStartMessage::query().first().await?;
    let (text, button) = match &stored {
        Some(row) => (row.message_text.clone(), row.button_text.clone()),
        None => (
            BotStartMessage::default_text().to_string(),
            "Open MetaIncomeHub".to_string(),
        ),
    };
    let app_url = laravel::config().app.url.clone();
    let markup = serde_json::json!({
        "inline_keyboard": [[{ "text": button, "web_app": { "url": app_url } }]]
    });
    let formatted = crate::services::telegram_format::to_markdown_v2(&text);
    let body = bot_api_response(
        bot_token,
        "sendMessage",
        serde_json::json!({
            "chat_id": chat_id,
            "text": formatted,
            "parse_mode": "MarkdownV2",
            "reply_markup": markup,
        }),
    )
    .await?;
    let description = body["description"].as_str().unwrap_or_default();
    if body["ok"].as_bool() != Some(true) && description.contains("can't parse entities") {
        tracing::warn!(
            chat_id,
            "telegram rejected the start message formatting; resending as plain text"
        );
        let _ = bot_api(
            bot_token,
            "sendMessage",
            serde_json::json!({
                "chat_id": chat_id,
                "text": text,
                "reply_markup": markup,
            }),
        )
        .await?;
    }
    Ok(())
}

/// Plain-text sendMessage (no parse mode), optional inline keyboard.
/// Used by the bot admin/broadcast flow where the text is admin-typed.
pub async fn send_message_plain(
    bot_token: &str,
    chat_id: i64,
    text: &str,
    reply_markup: Option<serde_json::Value>,
) -> laravel::Result<Option<serde_json::Value>> {
    let mut payload = serde_json::json!({ "chat_id": chat_id, "text": text });
    if let Some(markup) = reply_markup {
        payload["reply_markup"] = markup;
    }
    bot_api(bot_token, "sendMessage", payload).await
}

/// Source `edit_message_text` (plain text variant for bot admin messages).
pub async fn edit_message_text(
    bot_token: &str,
    chat_id: i64,
    message_id: i64,
    text: &str,
    reply_markup: Option<serde_json::Value>,
) -> laravel::Result<()> {
    let mut payload = serde_json::json!({
        "chat_id": chat_id,
        "message_id": message_id,
        "text": text,
    });
    if let Some(markup) = reply_markup {
        payload["reply_markup"] = markup;
    }
    let _ = bot_api(bot_token, "editMessageText", payload).await?;
    Ok(())
}

/// Source `send_excel_to_group`: forward a submission workbook to the
/// Instagram group (GROUP_CHAT_ID2) via sendDocument, Markdown caption.
/// Files over 50 MB are skipped (source behaviour). Best-effort.
#[allow(clippy::too_many_arguments)]
pub async fn send_excel_to_group(
    bot_token: &str,
    group_chat_id2: Option<&str>,
    file_bytes: Vec<u8>,
    file_name: &str,
    display_name: &str,
    telegram_id: Option<i64>,
    session_title: &str,
    target_date: &str,
    id_count: i64,
) {
    let Some(group) = group_chat_id2.filter(|g| !g.is_empty()) else {
        return;
    };
    if bot_token.is_empty() || file_bytes.len() > 50 * 1024 * 1024 {
        return;
    }
    let tg_line = telegram_id.map(|id| format!("\n🆔 *ID:* `{id}`")).unwrap_or_default();
    let caption = format!(
        "📄 *Excel Submission*\n👤 *User:* {}{}\n📋 *Session:* {}\n📅 *Date:* {}\n🔢 *IDs:* {}",
        escape_md_v1(display_name),
        tg_line,
        escape_md_v1(session_title),
        target_date,
        id_count
    );
    let url = format!("https://api.telegram.org/bot{bot_token}/sendDocument");
    // Audit B-M2: this send used to discard the result entirely — a
    // rejected workbook vanished with no trace. Check the HTTP status
    // and Telegram's `ok` field and log every failure (never the token).
    match client::post(&url)
        .form([
            ("chat_id", group.to_string()),
            ("caption", caption),
            ("parse_mode", "Markdown".to_string()),
        ])
        .attach(
            "document",
            client::Attachment::from_data(file_bytes, file_name.to_string())
                .mime("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        )
        .await
    {
        Ok(response) => {
            let status = response.status();
            let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
            if body["ok"].as_bool() != Some(true) {
                tracing::error!(
                    method = "sendDocument",
                    status = status.as_u16(),
                    error = %body,
                    "telegram send_excel_to_group failed — workbook not delivered to the group"
                );
            }
        }
        Err(error) => {
            tracing::error!(
                method = "sendDocument",
                %error,
                "telegram send_excel_to_group request failed — workbook not delivered to the group"
            );
        }
    }
}

/// Send a photo to a chat and return the `file_id` of the LARGEST size
/// Telegram stored (the `photo` array is ascending by size). Used for
/// coin photos (user order 2026-12-09): the upload goes to Telegram
/// Group 1 and only the file_id is persisted — no local copy is kept.
/// `None` on any failure (unconfigured token, API error, empty result),
/// so callers can keep the previous state untouched.
pub async fn send_photo(
    bot_token: &str,
    chat_id: &str,
    bytes: Vec<u8>,
    file_name: &str,
    mime: &str,
) -> laravel::Result<Option<String>> {
    if bot_token.is_empty() || chat_id.is_empty() {
        return Ok(None);
    }
    let url = format!("https://api.telegram.org/bot{bot_token}/sendPhoto");
    let response = client::post(&url)
        .form([("chat_id", chat_id.to_string())])
        .attach(
            "photo",
            client::Attachment::from_data(bytes, file_name.to_string()).mime(mime),
        )
        .await?;
    let status = response.status();
    let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
    if body["ok"].as_bool() != Some(true) {
        // Workstream K: never silent — the caller still gets `None`,
        // but the Telegram error is in the logs with its description.
        tracing::error!(
            status = status.as_u16(),
            error = %body,
            "telegram sendPhoto (file_id upload) failed"
        );
        return Ok(None);
    }
    Ok(body["result"]["photo"]
        .as_array()
        .and_then(|sizes| sizes.last())
        .and_then(|largest| largest["file_id"].as_str())
        .map(str::to_string))
}

/// Load an order's relations and send the buyer their status
/// notification (source `send_order_status_notification(order)` as used
/// by the admin quick-action and bulk actions).
pub async fn notify_order_status(bot_token: &str, order: &crate::models::Order) -> laravel::Result<()> {
    use crate::models::{Coin, GlobalPaymentMethod, OrderPayment, TelegramProfile};

    let coin = Coin::find(order.coin_id).await?;
    let payments = OrderPayment::query()
        .filter(OrderPayment::order_id.eq(order.id))
        .get()
        .await?;
    let globals = GlobalPaymentMethod::query().get().await?;
    let profile = match order.user_id {
        Some(uid) => {
            TelegramProfile::query()
                .filter(TelegramProfile::user_id.eq(uid))
                .first()
                .await?
        }
        None => None,
    };
    let (coin_name, sender_token_label) = match &coin {
        Some(coin) => (coin.name.clone(), coin.sender_token_label.clone()),
        None => (String::new(), String::new()),
    };
    let parts = OrderMessageParts {
        order_id: order.order_id.clone(),
        telegram_username: order.telegram_username.clone(),
        user_telegram_id: profile.as_ref().map(|p| p.telegram_id),
        coin_name,
        sender_token: order.sender_token.clone(),
        sender_token_label,
        coin_amount: order.coin_amount.clone(),
        total_amount: order.total_amount.to_string(),
        status: order.status.clone(),
        created_at: order.created_at,
        payments: payments
            .iter()
            .map(|p| {
                (
                    globals
                        .iter()
                        .find(|g| g.id == p.payment_method_id)
                        .map(|g| g.name.clone())
                        .unwrap_or_default(),
                    p.user_number.clone(),
                )
            })
            .collect(),
    };
    send_order_status_notification(bot_token, profile.as_ref().map(|p| p.telegram_id), &parts).await
}

/// Source `send_user_payment_report`: the personal payment report sent
/// after an admin processes a session report. Markdown (v1) format.
/// Returns true on success.
#[allow(clippy::too_many_arguments)]
pub async fn send_user_payment_report(
    bot_token: &str,
    chat_id: i64,
    session_title: &str,
    target_date: &str,
    ok_count: i64,
    rate: &str,
    total: &str,
    payments: &[(String, String)],
) -> bool {
    if bot_token.is_empty() {
        return false;
    }
    let payment_lines = if payments.is_empty() {
        "  _No payment methods_".to_string()
    } else {
        payments
            .iter()
            .map(|(method, number)| format!("  {}: `{}`", escape_md_v1(method), escape_md_v1(number)))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let text = format!(
        "📊 *Payment Report*\n━━━━━━━━━━━━━━━━━━━━\n📋 *Session:* {}\n📅 *Date:* {}\n\n✅ *Approved IDs:* {}\n💵 *Rate:* ৳{} per ID\n💰 *Total Payment:* ৳{}\n\n💳 *Payment Methods:*\n{}\n━━━━━━━━━━━━━━━━━━━━\n_Thank you for your work! 🎉_",
        escape_md_v1(session_title),
        target_date,
        ok_count,
        rate,
        total,
        payment_lines
    );
    let url = format!("https://api.telegram.org/bot{bot_token}/sendMessage");
    match client::post(&url)
        .json(serde_json::json!({
            "chat_id": chat_id,
            "text": text,
            "parse_mode": "Markdown",
            "disable_web_page_preview": true,
        }))
        .await
    {
        Ok(response) => response.successful(),
        Err(_) => false,
    }
}

pub async fn answer_callback(bot_token: &str, callback_id: &str, text: &str) -> laravel::Result<()> {
    let _ = bot_api(
        bot_token,
        "answerCallbackQuery",
        serde_json::json!({ "callback_query_id": callback_id, "text": text }),
    )
    .await?;
    Ok(())
}

/// Escape a string for Telegram MarkdownV2 (source `_escape_md`).
pub fn escape_md(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if "_*[]()~`>#+-=|{}.!".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Escape a string for Telegram Markdown v1 (source `_md` in telegram_bot.py:
/// only `_`, `*`, `[`, `` ` `` are escaped).
pub fn escape_md_v1(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if "_*[`".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Format a timestamp the way the source's `strftime` calls do, in the
/// app timezone (Asia/Dhaka) — audit B-M4: stored timestamps are UTC,
/// and rendering them unconverted put every caption/DM 6 hours off
/// (and on the wrong day for 00:00–05:59 local orders). Conversion
/// follows the codebase's zoned-conversion pattern (`Timestamp::in_tz`,
/// as in the framework time guide); on a conversion failure the UTC
/// rendering is kept rather than dropping the timestamp.
pub fn fmt_timestamp(ts: &laravel::time::Timestamp, pattern: &str) -> String {
    if let Ok(zoned) = ts.in_tz("Asia/Dhaka") {
        return zoned.format(pattern);
    }
    let iso = ts.to_string();
    let (date, time) = iso.split_once('T').unwrap_or((iso.as_str(), ""));
    let mut parts = date.split('-');
    let (year, month, day) = (
        parts.next().unwrap_or(""),
        parts.next().unwrap_or(""),
        parts.next().unwrap_or(""),
    );
    let hhmm = time.get(..5).unwrap_or("");
    match pattern {
        "%Y-%m-%d" => date.to_string(),
        "%b %d, %Y %H:%M" => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let month_name = month
                .parse::<usize>()
                .ok()
                .and_then(|m| MONTHS.get(m.wrapping_sub(1)))
                .copied()
                .unwrap_or("");
            format!("{month_name} {day}, {year} {hhmm}")
        }
        _ => iso,
    }
}

/// Plain-data snapshot of an order for bot messages (source `_build_message`
/// reads the ORM object; here callers pass the already-loaded fields).
pub struct OrderMessageParts {
    pub order_id: String,
    pub telegram_username: String,
    pub user_telegram_id: Option<i64>,
    pub coin_name: String,
    pub sender_token: String,
    pub sender_token_label: String,
    pub coin_amount: Decimal,
    pub total_amount: String,
    pub status: String,
    pub created_at: laravel::time::Timestamp,
    pub payments: Vec<(String, String)>, // (method name, user number)
}

/// Display an exact raw coin amount in K, in the established format:
/// whole K as `5K`, fractional K with two decimals (`5.50K`) — computed
/// in Decimal so fractional raw amounts never drift through f64.
fn amount_k_display(coin_amount: &Decimal) -> String {
    let k = coin_amount.clone() / Decimal::from(1000);
    if k.is_integer() {
        format!("{}K", k.normalized())
    } else {
        format!("{}K", k.round(2))
    }
}

/// Source `_build_message`: Markdown (v1) order caption for the group.
pub fn build_order_message(parts: &OrderMessageParts) -> String {
    let payments_str = if parts.payments.is_empty() {
        "  _None recorded_".to_string()
    } else {
        parts
            .payments
            .iter()
            .map(|(name, number)| format!("  {}: `{}`", escape_md_v1(name), escape_md_v1(number)))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let sender_line = if parts.sender_token.is_empty() {
        String::new()
    } else {
        let label = if parts.sender_token_label.is_empty() {
            "Sender Token"
        } else {
            &parts.sender_token_label
        };
        format!("{}: `{}`\n", escape_md_v1(label), escape_md_v1(&parts.sender_token))
    };

    let amount_display = amount_k_display(&parts.coin_amount);

    let (status_display, status_emoji) = match parts.status.as_str() {
        "approved" => ("Approved", "✅"),
        "rejected" => ("Rejected", "❌"),
        "cancelled" => ("Cancelled", "❌"),
        _ => ("Pending", "⏳"),
    };

    let user_id_line = match parts.user_telegram_id {
        Some(id) => format!("\n🆔 *ID:* `{id}`\n"),
        None => "\n".to_string(),
    };

    format!(
        "{status_emoji} *New Order* `#{}`\n\n👤 *User:* {}{}💰 *Coin:* {}\n📊 *Amount:* `{amount_display}`\n{sender_line}\n💳 *Payments:*\n{payments_str}\n\n💵 *Total:* `৳ {}`\n{status_emoji} {status_display}  •  _{}_",
        parts.order_id,
        escape_md_v1(&parts.telegram_username),
        user_id_line,
        escape_md_v1(&parts.coin_name),
        parts.total_amount,
        fmt_timestamp(&parts.created_at, "%b %d, %Y %H:%M"),
    )
}

/// Source `build_keyboard`: approve/reject inline keyboard; `active` locks
/// the chosen side ("approved" / "rejected").
pub fn build_keyboard(order_id: &str, active: Option<&str>) -> serde_json::Value {
    let approve_text = if active == Some("approved") {
        "✅ Approved"
    } else {
        "✅ Approve"
    };
    let reject_text = if active == Some("rejected") {
        "❌ Rejected"
    } else {
        "❌ Reject"
    };
    serde_json::json!({
        "inline_keyboard": [[
            { "text": approve_text, "callback_data": format!("approve:{order_id}") },
            { "text": reject_text, "callback_data": format!("reject:{order_id}") },
        ]]
    })
}

/// Source `edit_message_caption` (Markdown parse mode).
pub async fn edit_message_caption(
    bot_token: &str,
    chat_id: i64,
    message_id: i64,
    caption: &str,
    keyboard: serde_json::Value,
) -> laravel::Result<()> {
    let _ = bot_api(
        bot_token,
        "editMessageCaption",
        serde_json::json!({
            "chat_id": chat_id,
            "message_id": message_id,
            "caption": caption,
            "parse_mode": "Markdown",
            "reply_markup": keyboard,
        }),
    )
    .await?;
    Ok(())
}

/// Source `send_order_status_notification`: stylish personal message to the
/// buyer when an order is approved/cancelled. No-op without a chat id.
pub async fn send_order_status_notification(
    bot_token: &str,
    chat_id: Option<i64>,
    parts: &OrderMessageParts,
) -> laravel::Result<()> {
    let Some(chat_id) = chat_id else {
        return Ok(());
    };
    let (status_emoji, status_text) = if parts.status == "approved" {
        ("✅", "Approved")
    } else {
        ("❌", "Cancelled")
    };
    let amount_display = amount_k_display(&parts.coin_amount);
    let text = format!(
        "🪙 *Coin Order Update*\n━━━━━━━━━━━━━━━━━━━━\n📋 Order ID: `#{}`\n📅 Date: {}\n💰 Amount: {amount_display} {}\n💵 Price: ৳{}\n📊 Status: {status_emoji} {status_text}\n━━━━━━━━━━━━━━━━━━━━\nThank you for your order! 🎉",
        parts.order_id,
        fmt_timestamp(&parts.created_at, "%Y-%m-%d"),
        escape_md_v1(&parts.coin_name),
        parts.total_amount,
    );
    // Audit B-M1 (logging half): a rejected status DM must not pass
    // silently — `bot_api` already logs Telegram's error body, and this
    // layer adds the order context before returning.
    let delivered = bot_api(
        bot_token,
        "sendMessage",
        serde_json::json!({
            "chat_id": chat_id,
            "text": text,
            "parse_mode": "Markdown",
            "disable_web_page_preview": true,
        }),
    )
    .await?;
    if delivered.is_none() {
        tracing::error!(
            method = "sendMessage",
            order_id = %parts.order_id,
            chat_id,
            "order status notification was not delivered to the buyer"
        );
    }
    Ok(())
}

const TELEGRAM_PHOTO_SIZE_LIMIT: usize = 10 * 1024 * 1024;

/// Outcome of one Telegram photo send (workstream K): the stored
/// `file_id` on success, or the failure reason — Telegram failures are
/// data now, never a silent `None`.
pub enum PhotoSendOutcome {
    Sent(String),
    Failed(String),
}

/// Send a photo with caption + keyboard in one call (source
/// `_send_photo_then_message`). Returns the largest photo's file_id,
/// or the Telegram error description on failure (also logged).
pub async fn send_photo_message(
    bot_token: &str,
    chat_id: &str,
    bytes: Vec<u8>,
    file_name: &str,
    content_type: &str,
    caption: &str,
    keyboard: &serde_json::Value,
) -> laravel::Result<PhotoSendOutcome> {
    if bot_token.is_empty() {
        return Ok(PhotoSendOutcome::Failed("bot token not configured".to_string()));
    }
    let url = format!("https://api.telegram.org/bot{bot_token}/sendPhoto");
    let response = client::post(&url)
        .attach(
            "photo",
            client::Attachment::from_data(bytes, file_name.to_string()).mime(content_type.to_string()),
        )
        .form([
            ("chat_id", chat_id.to_string()),
            ("caption", caption.to_string()),
            ("parse_mode", "Markdown".to_string()),
            ("reply_markup", keyboard.to_string()),
        ])
        .await?;
    let status = response.status();
    let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
    if body["ok"].as_bool() != Some(true) {
        let description = body["description"]
            .as_str()
            .unwrap_or("unknown telegram error")
            .to_string();
        tracing::error!(
            status = status.as_u16(),
            error = %body,
            "telegram sendPhoto failed"
        );
        return Ok(PhotoSendOutcome::Failed(description));
    }
    let photos = body["result"]["photo"].as_array();
    match photos
        .and_then(|p| p.last())
        .and_then(|p| p["file_id"].as_str())
        .map(str::to_string)
    {
        Some(file_id) => Ok(PhotoSendOutcome::Sent(file_id)),
        None => Ok(PhotoSendOutcome::Failed("telegram returned no photo sizes".to_string())),
    }
}

/// Text fallback used when the photo cannot be sent (source
/// `_send_text_fallback`).
async fn send_text_fallback(
    bot_token: &str,
    chat_id: &str,
    parts: &OrderMessageParts,
    reason: &str,
) -> laravel::Result<()> {
    let text = format!(
        "{}\n\n_Screenshot unavailable: {}_",
        build_order_message(parts),
        escape_md_v1(reason)
    );
    let _ = bot_api(
        bot_token,
        "sendMessage",
        serde_json::json!({
            "chat_id": chat_id,
            "text": text,
            "parse_mode": "Markdown",
            "disable_web_page_preview": true,
            "reply_markup": build_keyboard(&parts.order_id, None),
        }),
    )
    .await?;
    Ok(())
}

/// Source `send_order_to_group`: photo+caption to the admin group, with a
/// styled text fallback. Workstream K: the outcome is explicit — the
/// stored file_id on success, or the failure reason (never silent).
pub async fn send_order_to_group(
    bot_token: &str,
    group_chat_id: &str,
    parts: &OrderMessageParts,
    screenshot: (Vec<u8>, String, String), // (bytes, file name, content type)
) -> laravel::Result<PhotoSendOutcome> {
    if bot_token.is_empty() || group_chat_id.is_empty() {
        return Ok(PhotoSendOutcome::Failed(
            "Telegram bot/group is not configured".to_string(),
        ));
    }
    let (bytes, file_name, content_type) = screenshot;
    if bytes.len() > TELEGRAM_PHOTO_SIZE_LIMIT {
        send_text_fallback(bot_token, group_chat_id, parts, "Image exceeds 10 MB limit").await?;
        return Ok(PhotoSendOutcome::Failed(
            "screenshot exceeds Telegram's 10 MB photo limit (text fallback sent)".to_string(),
        ));
    }
    let caption = build_order_message(parts);
    let keyboard = build_keyboard(&parts.order_id, None);
    match send_photo_message(
        bot_token,
        group_chat_id,
        bytes,
        &file_name,
        &content_type,
        &caption,
        &keyboard,
    )
    .await?
    {
        PhotoSendOutcome::Sent(file_id) => Ok(PhotoSendOutcome::Sent(file_id)),
        PhotoSendOutcome::Failed(reason) => {
            send_text_fallback(bot_token, group_chat_id, parts, "Photo upload failed").await?;
            Ok(PhotoSendOutcome::Failed(reason))
        }
    }
}

/// Source `getFile`: resolve a file_id to its Telegram file path.
pub async fn get_file_path(bot_token: &str, file_id: &str) -> laravel::Result<Option<String>> {
    let result = bot_api(bot_token, "getFile", serde_json::json!({ "file_id": file_id })).await?;
    Ok(result
        .as_ref()
        .and_then(|r| r["file_path"].as_str())
        .map(str::to_string))
}

/// Audit P-M1 (remainder): `getFile` paths stay valid for about an
/// hour, yet every proxy view paid a fresh Bot API round-trip before
/// the download could even start. Cache the resolved path for
/// 50 minutes (keyed by a hash of token + file_id — neither value is
/// stored), so repeat views go straight to the download. Cache
/// failures degrade to the old behaviour, never to an error page.
async fn resolve_file_path(bot_token: &str, file_id: &str) -> laravel::Result<Option<String>> {
    let digest = Sha256::digest(format!("{bot_token}:{file_id}").as_bytes());
    let key = format!("telegram-file-path:{}", hex_encode(&digest));
    if let Ok(Some(path)) = laravel::cache::get::<String>(&key).await {
        return Ok(Some(path));
    }
    let path = get_file_path(bot_token, file_id).await?;
    if let Some(path) = &path {
        let _ = laravel::cache::put(&key, path.clone(), 50.minutes()).await;
    }
    Ok(path)
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Stream a Telegram file to the browser (audit P-M1): resolves the
/// (cached) file path, then pipes the download chunk-by-chunk
/// instead of buffering the whole file in memory. The bot token and
/// the `api.telegram.org/file/bot…` URL never reach the browser.
/// `None` = Telegram has no such file (callers answer 404).
pub async fn proxy_file(
    bot_token: &str,
    file_id: &str,
    cache_control: &str,
) -> laravel::Result<Option<Response>> {
    if bot_token.is_empty() || file_id.is_empty() {
        return Ok(None);
    }
    let Some(file_path) = resolve_file_path(bot_token, file_id).await? else {
        return Ok(None);
    };
    let url = format!("https://api.telegram.org/file/bot{bot_token}/{file_path}");
    let response = client::get(&url).stream().await?;
    if !response.successful() {
        return Ok(None);
    }
    let content_type = response.header("content-type").unwrap_or("image/jpeg").to_string();
    let streamed = Streamed::channel(async move |sender| {
        let mut chunks = response.chunks();
        while let Some(chunk) = chunks.try_next().await? {
            sender.send(chunk).await?;
        }
        Ok(())
    })
    .content_type(content_type)
    .with_header("cache-control", cache_control.to_string());
    Ok(Some(streamed.into_response()))
}

// ── Webhook update deduplication (audit B-M13) ─────────────────────

/// Outcome of claiming a Telegram `update_id` before processing.
#[derive(Debug, PartialEq, Eq)]
pub enum UpdateClaim {
    /// This request owns the update and must process it.
    Claimed,
    /// The update already completed — acknowledge, run nothing.
    Duplicate,
    /// Another request is processing it right now — answer non-200
    /// so Telegram redelivers after the owner settles.
    InFlight,
}

/// How long an uncompleted claim may sit before a redelivery may
/// take it over (the owner crashed mid-processing).
const UPDATE_CLAIM_STALE_MINUTES: i64 = 5;
/// Completed dedup rows are kept this long, then pruned on claim.
const UPDATE_DEDUP_RETENTION_DAYS: i64 = 7;

pub async fn claim_telegram_update(update_id: i64) -> laravel::Result<UpdateClaim> {
    let prune_before: laravel::time::Timestamp =
        (laravel::now() - UPDATE_DEDUP_RETENTION_DAYS.days()).into();
    let _ = ProcessedTelegramUpdate::query()
        .filter(ProcessedTelegramUpdate::created_at.lt(prune_before))
        .delete()
        .await;

    match create!(ProcessedTelegramUpdate {
        update_id,
        completed_at: None,
    })
    .await
    {
        Ok(_) => Ok(UpdateClaim::Claimed),
        Err(error) if laravel::db::is_unique_violation(&error) => {
            let Some(existing) = ProcessedTelegramUpdate::query()
                .filter(ProcessedTelegramUpdate::update_id.eq(update_id))
                .first()
                .await?
            else {
                // The row vanished between the failed insert and the
                // re-read (owner released it after an error) — let
                // Telegram redeliver rather than guess.
                return Ok(UpdateClaim::InFlight);
            };
            if existing.completed_at.is_some() {
                return Ok(UpdateClaim::Duplicate);
            }
            // Stale-claim takeover, conditional so two redeliveries
            // cannot both win it.
            let stale_before: laravel::time::Timestamp =
                (laravel::now() - UPDATE_CLAIM_STALE_MINUTES.minutes()).into();
            let taken = update!(ProcessedTelegramUpdate::query()
                .filter(ProcessedTelegramUpdate::id.eq(existing.id))
                .filter(ProcessedTelegramUpdate::completed_at.is_null())
                .filter(ProcessedTelegramUpdate::updated_at.lt(stale_before)) {
                updated_at: now_stamp(),
            })
            .await?;
            if taken > 0 {
                Ok(UpdateClaim::Claimed)
            } else {
                Ok(UpdateClaim::InFlight)
            }
        }
        Err(error) => Err(error),
    }
}

fn now_stamp() -> laravel::time::Timestamp {
    laravel::now().into()
}

/// Stamp a claimed update completed; later redeliveries are
/// acknowledged without re-running side effects.
pub async fn complete_telegram_update(update_id: i64) -> laravel::Result<()> {
    update!(ProcessedTelegramUpdate::query()
        .filter(ProcessedTelegramUpdate::update_id.eq(update_id)) {
        completed_at: Some(now_stamp()),
    })
    .await?;
    Ok(())
}

/// Release a claim after a processing error so Telegram's
/// redelivery can retry the update instead of being deduped away.
pub async fn release_telegram_update(update_id: i64) -> laravel::Result<()> {
    ProcessedTelegramUpdate::query()
        .filter(ProcessedTelegramUpdate::update_id.eq(update_id))
        .filter(ProcessedTelegramUpdate::completed_at.is_null())
        .delete()
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Clearly fake token — the fixture signs and verifies with the same
    // value, so any string exercises the HMAC chain.
    const TOKEN: &str = "123456789:fake-token-for-unit-tests-only";

    fn signed_init_data(auth_date: i64) -> String {
        use hmac::Mac;
        let user = r#"{"id":279058397,"first_name":"Vladislav","last_name":"Kibenko","username":"vdkfrost","language_code":"ru","is_premium":true}"#;
        let pairs = [
            ("auth_date", auth_date.to_string()),
            ("query_id", "AAHdF6IQAAAAAN0XohDhrOrc".to_string()),
            ("user", user.to_string()),
        ];
        let mut sorted = pairs.to_vec();
        sorted.sort_by(|a, b| a.0.cmp(b.0));
        let check = sorted
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut secret = HmacSha256::new_from_slice(b"WebAppData").unwrap();
        secret.update(TOKEN.as_bytes());
        let key = secret.finalize().into_bytes();
        let mut mac = HmacSha256::new_from_slice(&key).unwrap();
        mac.update(check.as_bytes());
        let hash = mac
            .finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let encoded_user = user.replace('%', "%25").replace('&', "%26").replace('=', "%3D");
        format!("query_id=AAHdF6IQAAAAAN0XohDhrOrc&user={encoded_user}&auth_date={auth_date}&hash={hash}")
    }

    #[test]
    fn verifies_valid_init_data() {
        let now = 1_700_000_000;
        let data = signed_init_data(now - 60);
        let user = verify_init_data(&data, TOKEN, now).expect("valid init data");
        assert_eq!(user.id, 279058397);
        assert_eq!(user.username, "vdkfrost");
        assert!(user.is_premium);
    }

    #[test]
    fn rejects_tampered_and_expired() {
        let now = 1_700_000_000;
        let data = signed_init_data(now - 60);
        let tampered = data.replace("vdkfrost", "mallory");
        assert!(verify_init_data(&tampered, TOKEN, now).is_none());
        let expired = signed_init_data(now - 90_000);
        assert!(verify_init_data(&expired, TOKEN, now).is_none());
        assert!(verify_init_data(&data, "", now).is_none());
    }

    #[test]
    fn fmt_timestamp_renders_in_asia_dhaka_not_utc() {
        // Audit B-M4: 2026-12-09T20:00Z is 2026-12-10 02:00 in Dhaka.
        let ts = "2026-12-09T20:00:00Z".parse::<laravel::time::Timestamp>().expect("ts");
        assert_eq!(fmt_timestamp(&ts, "%b %d, %Y %H:%M"), "Dec 10, 2026 02:00");
        assert_eq!(fmt_timestamp(&ts, "%Y-%m-%d"), "2026-12-10");
    }

    #[test]
    fn escapes_markdown_v2() {
        assert_eq!(escape_md("a_b.c!"), "a\\_b\\.c\\!");
    }

    #[test]
    fn escapes_markdown_v1_subset() {
        assert_eq!(escape_md_v1("a_b*c[d`e.f!"), "a\\_b\\*c\\[d\\`e.f!");
    }

    #[test]
    fn keyboard_locks_the_active_side() {
        let kb = build_keyboard("MIH-ABC1234567", None);
        assert_eq!(kb["inline_keyboard"][0][0]["text"], "✅ Approve");
        assert_eq!(kb["inline_keyboard"][0][0]["callback_data"], "approve:MIH-ABC1234567");
        let kb = build_keyboard("MIH-ABC1234567", Some("approved"));
        assert_eq!(kb["inline_keyboard"][0][0]["text"], "✅ Approved");
        assert_eq!(kb["inline_keyboard"][0][1]["text"], "❌ Reject");
    }

    #[test]
    fn order_message_matches_source_shape() {
        let parts = OrderMessageParts {
            order_id: "MIH-ABC1234567".to_string(),
            telegram_username: "@buyer_one".to_string(),
            user_telegram_id: Some(42),
            coin_name: "PopCoin".to_string(),
            sender_token: String::new(),
            sender_token_label: "Sender Username / Coupon Code".to_string(),
            coin_amount: "5500".parse::<Decimal>().expect("decimal"),
            total_amount: "275.00".to_string(),
            status: "pending".to_string(),
            created_at: laravel::time::Timestamp::from_second(1_700_000_000).expect("ts"),
            payments: vec![("bKash".to_string(), "01700000000".to_string())],
        };
        let msg = build_order_message(&parts);
        assert!(msg.starts_with("⏳ *New Order* `#MIH-ABC1234567`"), "{msg}");
        assert!(msg.contains("👤 *User:* @buyer\\_one"), "{msg}");
        assert!(msg.contains("🆔 *ID:* `42`"), "{msg}");
        assert!(msg.contains("📊 *Amount:* `5.50K`"), "{msg}");
        assert!(msg.contains("  bKash: `01700000000`"), "{msg}");
        assert!(msg.contains("💵 *Total:* `৳ 275.00`"), "{msg}");
        assert!(msg.contains("⏳ Pending"), "{msg}");
    }
}
