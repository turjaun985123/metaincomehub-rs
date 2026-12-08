//! Telegram WebApp auth + Bot API, ported from `telegram_auth/auth_utils.py`,
//! `coins/telegram_bot.py` and `coins/telegram_webhook.py` (source behaviour).

use hmac::{Hmac, Mac};
use laravel::http::client;
use laravel::model::{create, update};
use serde::Deserialize;
use sha2::Sha256;

use crate::models::{BotStartMessage, TelegramProfile, User};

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
pub async fn get_or_create_telegram_user(
    data: &TelegramUserData,
) -> laravel::Result<(User, TelegramProfile, bool)> {
    if let Some(profile) = TelegramProfile::query()
        .filter(TelegramProfile::telegram_id.eq(data.id))
        .first()
        .await?
    {
        let user = User::find(profile.user_id as u64)
            .await?
            .ok_or_else(|| laravel::Error::msg("telegram profile without user"))?;

        let mut profile = profile;
        let changed = profile.username != data.username
            || profile.first_name != data.first_name
            || profile.last_name != data.last_name
            || profile.language_code != data.language_code
            || profile.is_premium != data.is_premium;
        if changed {
            update!(profile {
                username: data.username.clone(),
                first_name: data.first_name.clone(),
                last_name: data.last_name.clone(),
                language_code: data.language_code.clone(),
                is_premium: data.is_premium,
            })
            .await?;
        }
        return Ok((user, profile, false));
    }

    let name = if !data.first_name.is_empty() {
        format!("{} {}", data.first_name, data.last_name)
            .trim()
            .to_string()
    } else if !data.username.is_empty() {
        data.username.clone()
    } else {
        format!("tg:{}", data.id)
    };

    let user = create!(User {
        name,
        email: format!("tg_{}@telegram.local", data.id),
        password: laravel::str::random(48),
    })
    .await?;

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
    if !response.successful() {
        return Ok(None);
    }
    let body: serde_json::Value = response.json()?;
    if body["ok"].as_bool() == Some(true) {
        Ok(Some(body["result"].clone()))
    } else {
        Ok(None)
    }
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
    let mut payload = serde_json::json!({
        "chat_id": chat_id,
        "text": text,
    });
    payload["reply_markup"] = markup;
    // The /start message is stored as plain/Markdown text in the source admin;
    // it is sent without parse_mode there (sendMessage in telegram_bot.py
    // escapes for MarkdownV2 only for order messages)...
    let _ = bot_api(bot_token, "sendMessage", payload).await?;
    Ok(())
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
        let encoded_user = user
            .replace('%', "%25")
            .replace('&', "%26")
            .replace('=', "%3D");
        format!(
            "query_id=AAHdF6IQAAAAAN0XohDhrOrc&user={encoded_user}&auth_date={auth_date}&hash={hash}"
        )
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
    fn escapes_markdown_v2() {
        assert_eq!(escape_md("a_b.c!"), "a\\_b\\.c\\!");
    }
}
