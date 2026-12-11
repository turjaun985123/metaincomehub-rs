//! Web admin login (source parity: Django admin's username/password login
//! at `/admin/`). The RS port originally had no web login at all — the
//! only sign-in was Telegram WebApp initData — so the custom admin panel
//! could never be reached from a plain browser. These handlers accept the
//! SAME credentials as the bot `/admin` login (`bot_admin.rs`): a `User`
//! matched by email or name, `is_admin` required, framework hash check.

use laravel::auth::{Auth, Authenticated};
use laravel::config::Section;
use laravel::http::Response;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::config::services::Telegram;
use crate::http::middleware::ADMIN_INTENDED;
use crate::models::{AdminPasswordReset, BotAdminSession, User};
use crate::services::telegram;

#[laravel::input]
pub struct AdminLoginInput {
    pub username: Option<String>,
    pub password: Option<String>,
}

/// Login form. Deliberately NOT `#[laravel::auth::page(login)]`:
/// `home::require_telegram` holds that mark (the source's `LOGIN_URL`),
/// so guests hitting protected pages keep landing on the Telegram gate;
/// this page is reached by its direct URL instead.
pub async fn login_page() -> laravel::Result<Page> {
    Ok(inertia::render("Admin/Login", props! {}))
}

fn invalid_login() -> laravel::Result<Response> {
    inertia::flash("error", "Invalid username or password.")?;
    Ok(Redirect::to("/admin/login/").into_response())
}

/// Authenticate an admin by username (email or name) + password — the
/// exact lookup the bot `/admin` command performs — then establish the
/// framework web session (same `auth.login` the tg-login flow uses).
/// On success the admin lands on the panel URL they originally asked
/// for (stored by the `admin_gate` middleware), or the dashboard.
pub async fn login(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Response> {
    let input: AdminLoginInput = request.parse().unwrap_or(AdminLoginInput {
        username: None,
        password: None,
    });
    let (Some(username), Some(password)) = (input.username, input.password) else {
        return invalid_login();
    };
    let username = username.trim().to_string();
    if username.is_empty() || password.is_empty() {
        return invalid_login();
    }

    let user = User::query()
        .filter(User::email.eq(username.clone()))
        .first()
        .await?
        .or(User::query().filter(User::name.eq(username)).first().await?);

    let authenticated = match &user {
        Some(user) if user.is_admin => laravel::hash::check(&password, &user.password).await,
        _ => false,
    };

    let Some(user) = user.filter(|_| authenticated) else {
        return invalid_login();
    };

    auth.login(&user).await?;

    // Honour the URL the guest originally asked for, as long as it is
    // a panel URL (never the login/logout endpoints themselves).
    let target = session
        .pull::<String>(ADMIN_INTENDED)
        .filter(|url| {
            url == "/admin" || (url.starts_with("/admin/") && url != "/admin/login/" && url != "/admin/logout/")
        })
        .map(|url| if url == "/admin" { "/admin/".to_string() } else { url })
        .unwrap_or_else(|| "/admin/".to_string());
    Ok(Redirect::to(target).into_response())
}

/// End the web session and return to the login page.
pub async fn logout(auth: Auth<User>) -> laravel::Result<Response> {
    auth.logout().await?;
    Ok(Redirect::to("/admin/login/").into_response())
}

// ── Forgotten password (Telegram-delivered reset code) ──────────────
// The user's own design (2026-12-09): there is NO "forgot password"
// link on the login page. The recovery page lives at the unlinked
// /admin/forgottenpassword URL, which admins save ahead of time —
// together with the recovery Telegram ID they store on their account
// from the Security page. A reset code is sent by the bot
// to that SAVED Telegram ID only, and the page identifies the
// account by that same ID alone (user ruling 2026-12-09: Telegram
// ID only — no username/user-id entry). Flow (user, 2026-12-09):
// page 1 sends the code AND confirms it; only a confirmed code
// leads to page 2 (/admin/forgottenpassword/password/), which takes
// the new password and only then burns the code. Every response is
// generic — nothing reveals whether an account exists, is an admin,
// or has a recovery ID saved.

const FORGOT_GENERIC_MESSAGE: &str =
    "If that admin account exists and has a recovery Telegram ID saved, a reset code has been sent.";
const RESET_CODE_TTL_MINUTES: i64 = 10;
const RESET_MAX_ATTEMPTS: i64 = 5;
const RESET_HOURLY_CAP: u64 = 5;

#[laravel::input]
pub struct AdminForgotInput {
    pub telegram_id: Option<String>,
}

#[laravel::input]
pub struct AdminConfirmInput {
    pub code: Option<String>,
}

#[laravel::input]
pub struct AdminPasswordInput {
    pub password: Option<String>,
    pub password_confirmation: Option<String>,
}

/// Session keys for the two-step recovery flow: page 1 stores the
/// pending Telegram ID when a code is requested; a successful code
/// confirmation adds the confirmed reset row + account. Page 2 (new
/// password) requires the confirmed pair.
const FORGOT_PENDING_TELEGRAM_ID: &str = "forgot_pending_telegram_id";
const FORGOT_CONFIRMED_RESET_ID: &str = "forgot_confirmed_reset_id";
const FORGOT_CONFIRMED_USER_ID: &str = "forgot_confirmed_user_id";

fn now() -> Timestamp {
    laravel::now().into()
}

/// The recovery lookup (user ruling 2026-12-09, later the same day):
/// the page accepts ONLY the recovery Telegram ID saved on the
/// account — matched against `users.recovery_telegram_id`, admins
/// only. Usernames, emails and database user IDs deliberately do NOT
/// match: with an identifier anyone can guess, anyone could spray
/// meaningless reset requests at the server; the saved Telegram ID
/// is the one identifier only the account owner knows is theirs.
async fn find_admin_by_recovery_id(raw: &str) -> laravel::Result<Option<User>> {
    let Ok(telegram_id) = raw.parse::<i64>() else {
        return Ok(None);
    };
    Ok(User::query()
        .filter(User::recovery_telegram_id.eq(telegram_id))
        .first()
        .await?
        .filter(|u| u.is_admin))
}

fn hash_reset_code(user_id: i64, code: &str) -> String {
    format!("{:x}", Sha256::digest(format!("{user_id}:{code}").as_bytes()))
}

fn generate_reset_code() -> String {
    let digest = Sha256::digest(laravel::str::random(32).as_bytes());
    let n = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) % 900_000 + 100_000;
    n.to_string()
}

pub async fn forgotten_page() -> laravel::Result<Page> {
    Ok(inertia::render("Admin/ForgottenPassword", props! {}))
}

/// Request a reset code. Always answers with the same generic message;
/// a code is only created (and sent) for an admin who saved a recovery
/// Telegram ID, subject to the resend cooldown + hourly cap.
pub async fn forgotten_request(
    telegram_config: Section<Telegram>,
    session: Session,
    request: Request,
) -> laravel::Result<Response> {
    let input: AdminForgotInput = request.parse().unwrap_or(AdminForgotInput { telegram_id: None });
    let telegram_id = input.telegram_id.unwrap_or_default().trim().to_string();

    let matched = if telegram_id.is_empty() {
        None
    } else {
        find_admin_by_recovery_id(&telegram_id).await?
    };
    match matched {
        Some(user) => {
            // Page 1 continues with the confirm step: remember which
            // account the code was requested for (session only, never
            // the URL), and drop any confirmed state from an earlier
            // run — a fresh request restarts the flow.
            session.put(FORGOT_PENDING_TELEGRAM_ID, telegram_id);
            let _ = session.pull::<String>(FORGOT_CONFIRMED_RESET_ID);
            let _ = session.pull::<String>(FORGOT_CONFIRMED_USER_ID);
            issue_reset_code(&user, telegram_config.bot_token()).await?;
        }
        None => {
            // Server-side only — the response stays generic either
            // way, so a requester learns nothing from this.
            tracing::warn!("admin password reset requested with an unmatched recovery telegram id");
        }
    }

    inertia::flash("status", FORGOT_GENERIC_MESSAGE)?;
    Ok(Redirect::to("/admin/forgottenpassword").into_response())
}

async fn issue_reset_code(user: &User, bot_token: &str) -> laravel::Result<()> {
    let user_id = user.id as i64;
    let Some(recovery_telegram_id) = user.recovery_telegram_id else {
        // No recovery ID saved ahead of time: nothing is sent and
        // recovery for this account stays owner-assisted. Logged
        // server-side only — the response stays generic.
        tracing::warn!(
            user_id,
            "admin password reset requested but no recovery telegram id is saved"
        );
        return Ok(());
    };

    // Resend cooldown: at most one code per minute per account.
    let recent = AdminPasswordReset::query()
        .filter(AdminPasswordReset::user_id.eq(user_id))
        .filter(AdminPasswordReset::created_at.gt(laravel::now() + (-1).minutes()))
        .count()
        .await?;
    if recent > 0 {
        return Ok(());
    }
    // Hourly cap: at most 5 codes per account per hour.
    let last_hour = AdminPasswordReset::query()
        .filter(AdminPasswordReset::user_id.eq(user_id))
        .filter(AdminPasswordReset::created_at.gt(laravel::now() + (-1).hours()))
        .count()
        .await?;
    if last_hour >= RESET_HOURLY_CAP {
        return Ok(());
    }

    // A fresh code invalidates every earlier unused code.
    for stale in AdminPasswordReset::query()
        .filter(AdminPasswordReset::user_id.eq(user_id))
        .filter(AdminPasswordReset::used_at.is_null())
        .get()
        .await?
    {
        stale.delete().await?;
    }

    let code = generate_reset_code();
    let entry = create!(AdminPasswordReset {
        user_id,
        code_hash: hash_reset_code(user_id, &code),
        expires_at: laravel::now() + RESET_CODE_TTL_MINUTES.minutes(),
    })
    .await?;

    let text = format!(
        "🔐 MetaIncomeHub admin password reset\n\nYour reset code is: {code}\n\nEnter it on the recovery page within {RESET_CODE_TTL_MINUTES} minutes. If you didn't request this, ignore this message — your password has not changed."
    );
    // Audit B-M3: a code that Telegram did not accept was still
    // counted by the cooldown/hourly cap above (both count rows), so
    // phantom failures locked the owner out. Only delivered codes
    // count: on a non-delivery the just-created row is deleted and
    // an immediate retry is allowed. The caller still flashes the
    // same generic message (no enumeration) — the failure is logged
    // here instead of being claimed as a send.
    let delivered = telegram::send_message_plain(bot_token, recovery_telegram_id, &text, None).await;
    match delivered {
        Ok(Some(_)) => Ok(()),
        Ok(None) => {
            tracing::error!(
                user_id,
                recovery_telegram_id,
                "admin password reset code was not delivered by telegram; reset row removed so the attempt does not burn the resend cooldown or hourly cap"
            );
            entry.delete().await?;
            Ok(())
        }
        Err(error) => {
            tracing::error!(
                user_id,
                recovery_telegram_id,
                %error,
                "admin password reset code send failed; reset row removed so the attempt does not burn the resend cooldown or hourly cap"
            );
            entry.delete().await?;
            Ok(())
        }
    }
}

fn invalid_reset() -> laravel::Result<Response> {
    inertia::flash("error", "Invalid or expired code.")?;
    Ok(Redirect::to("/admin/forgottenpassword").into_response())
}

/// Page 1, step 2: confirm the code (user flow 2026-12-09 — this
/// page sends the code AND confirms it; only then does the flow move
/// to the password page). A correct code marks the reset as
/// confirmed in the session (the code itself is NOT burned yet) and
/// redirects to the password page. Code failures all share one
/// generic error; a wrong try burns one of the code's 5 attempts.
pub async fn forgotten_confirm(session: Session, request: Request) -> laravel::Result<Response> {
    let input: AdminConfirmInput = request.parse().unwrap_or(AdminConfirmInput { code: None });
    let code = input.code.unwrap_or_default().trim().to_string();

    let Some(pending) = session.get::<String>(FORGOT_PENDING_TELEGRAM_ID) else {
        return invalid_reset();
    };
    let Some(user) = find_admin_by_recovery_id(&pending).await? else {
        return invalid_reset();
    };
    let user_id = user.id as i64;

    let Some(mut entry) = AdminPasswordReset::query()
        .filter(AdminPasswordReset::user_id.eq(user_id))
        .filter(AdminPasswordReset::used_at.is_null())
        .order_by(AdminPasswordReset::id.desc())
        .first()
        .await?
    else {
        return invalid_reset();
    };

    if entry.attempts >= RESET_MAX_ATTEMPTS || entry.expires_at <= now() {
        return invalid_reset();
    }

    if entry.code_hash != hash_reset_code(user_id, &code) {
        let attempts = entry.attempts + 1;
        update!(entry { attempts }).await?;
        return invalid_reset();
    }

    session.put(FORGOT_CONFIRMED_RESET_ID, entry.id.to_string());
    session.put(FORGOT_CONFIRMED_USER_ID, user_id.to_string());
    Ok(Redirect::to("/admin/forgottenpassword/password/").into_response())
}

/// New-password rules shared by the reset flow and the Security
/// page change form (change-password audit 2026-12-11): at least 8
/// *characters* (the old byte count let a 4-character Bengali
/// password pass), and at most 72 *bytes* — bcrypt silently ignores
/// everything past 72 bytes, so longer passwords would be weaker
/// than they look and two different long passwords could collide.
fn new_password_error(password: &str, confirmation: &str) -> Option<&'static str> {
    if password.chars().count() < 8 {
        return Some("New password must be at least 8 characters.");
    }
    if password.len() > 72 {
        return Some("New password must be at most 72 bytes long.");
    }
    if password != confirmation {
        return Some("Passwords do not match.");
    }
    None
}

/// Page 2: new password only. Requires the session's confirmed-reset
/// state; without it the visitor is bounced back to page 1.
pub async fn forgotten_password_page(session: Session) -> laravel::Result<Response> {
    if session.get::<String>(FORGOT_CONFIRMED_RESET_ID).is_some() {
        Ok(inertia::render("Admin/ForgottenPasswordPassword", props! {}).into_response())
    } else {
        Ok(Redirect::to("/admin/forgottenpassword").into_response())
    }
}

/// Page 2 submit: set the new password, THEN burn the code. The
/// code's 10-minute expiry is re-checked here — if it lapsed between
/// confirmation and submit, the flow fails generic and restarts at
/// page 1. On success every other outstanding code and all bot admin
/// sessions for the account are dropped, the session flow state is
/// cleared, and the changed password hash makes the framework reject
/// the user's other web sessions on their next request (per-session
/// password fingerprint).
pub async fn forgotten_password_set(session: Session, request: Request) -> laravel::Result<Response> {
    let (Some(reset_id), Some(user_id)) = (
        session.get::<String>(FORGOT_CONFIRMED_RESET_ID),
        session.get::<String>(FORGOT_CONFIRMED_USER_ID),
    ) else {
        return Ok(Redirect::to("/admin/forgottenpassword").into_response());
    };

    let input: AdminPasswordInput = request.parse().unwrap_or(AdminPasswordInput {
        password: None,
        password_confirmation: None,
    });
    let password = input.password.unwrap_or_default();
    let confirmation = input.password_confirmation.unwrap_or_default();

    if let Some(error) = new_password_error(&password, &confirmation) {
        inertia::flash("error", error)?;
        return Ok(Redirect::to("/admin/forgottenpassword/password/").into_response());
    }

    let clear_flow_state = |session: &Session| {
        let _ = session.pull::<String>(FORGOT_PENDING_TELEGRAM_ID);
        let _ = session.pull::<String>(FORGOT_CONFIRMED_RESET_ID);
        let _ = session.pull::<String>(FORGOT_CONFIRMED_USER_ID);
    };

    let (Ok(reset_id), Ok(user_id)) = (reset_id.parse::<i64>(), user_id.parse::<i64>()) else {
        clear_flow_state(&session);
        return invalid_reset();
    };
    let Some(mut entry) = AdminPasswordReset::find(reset_id).await? else {
        clear_flow_state(&session);
        return invalid_reset();
    };
    if entry.user_id != user_id || entry.used_at.is_some() || entry.expires_at <= now() {
        clear_flow_state(&session);
        return invalid_reset();
    }
    let Some(mut user) = User::find(user_id as u64).await? else {
        clear_flow_state(&session);
        return invalid_reset();
    };

    update!(user {
        password: laravel::hash::make(&password).await?,
    })
    .await?;
    update!(entry { used_at: Some(now()) }).await?;
    for other in AdminPasswordReset::query()
        .filter(AdminPasswordReset::user_id.eq(user_id))
        .filter(AdminPasswordReset::used_at.is_null())
        .get()
        .await?
    {
        other.delete().await?;
    }
    for bot_session in BotAdminSession::query()
        .filter(BotAdminSession::user_id.eq(user_id))
        .get()
        .await?
    {
        bot_session.delete().await?;
    }
    clear_flow_state(&session);

    inertia::flash("status", "Password updated — sign in with your new password.")?;
    Ok(Redirect::to("/admin/login/").into_response())
}

/// Admin Security page (user order 2026-12-09): the password-recovery
/// card moved off the Dashboard into its own section, after Configs.
/// It carries the signed-in admin's saved recovery Telegram ID.
pub async fn security_page(user: Authenticated<User>) -> laravel::Result<Page> {
    if !user.is_admin {
        return Err(laravel::abort(403));
    }
    let recovery_telegram_id = user.recovery_telegram_id.map(|id| id.to_string()).unwrap_or_default();
    Ok(inertia::render("Admin/Security", props! { recovery_telegram_id }))
}

#[laravel::input]
pub struct RecoveryTelegramInput {
    pub telegram_id: Option<String>,
}

/// Security page form: save (or clear) the signed-in admin's
/// recovery Telegram ID — the chat the forgotten-password code is
/// sent to. It must be set ahead of time, before the password is ever
/// forgotten; there is deliberately no way to set it while locked out.
pub async fn save_recovery_telegram(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let Some(mut user) = auth.user().await? else {
        return Ok(Redirect::to("/admin/login/").into_response());
    };
    if !user.is_admin {
        return Err(laravel::abort(403));
    }
    let input: RecoveryTelegramInput = request.parse().unwrap_or(RecoveryTelegramInput { telegram_id: None });
    let raw = input.telegram_id.unwrap_or_default().trim().to_string();
    let recovery_telegram_id = if raw.is_empty() {
        None
    } else {
        match raw.parse::<i64>() {
            Ok(id) => Some(id),
            Err(_) => {
                inertia::flash(
                    "error",
                    "Recovery Telegram ID must be a number (your Telegram user ID).",
                )?;
                return Ok(Redirect::to("/admin/security/").into_response());
            }
        }
    };
    update!(user { recovery_telegram_id }).await?;
    inertia::flash("status", "Recovery Telegram ID saved.")?;
    Ok(Redirect::to("/admin/security/").into_response())
}

#[laravel::input]
pub struct ChangePasswordInput {
    pub current_password: Option<String>,
    pub password: Option<String>,
    pub password_confirmation: Option<String>,
}

/// Security page form: change the signed-in admin's password (user
/// report 2026-12-10 — the custom panel had no way to do this; the
/// source's Django admin did). The current password is verified
/// against the account hash first, so an unlocked browser alone
/// cannot take the account over. The new-password rules are the
/// forgotten-password flow's, word for word. `auth.update_password`
/// hashes + stores and refreshes this session's password fingerprint
/// (this device stays signed in; every other web session fails the
/// fingerprint check on its next request). Bot admin sessions and
/// any outstanding reset codes are dropped, exactly as a completed
/// reset drops them.
///
/// Audit 2026-12-11 hardening: the verify + update + revocations run
/// in one transaction with the user row locked, so two concurrent
/// change requests cannot both verify the old password and silently
/// overwrite each other, and a failure mid-way cannot leave the
/// password changed but bot sessions/reset codes alive. Revocations
/// are set-based deletes. The route throttle (10/min) is keyed by
/// the authenticated user, so guessing is capped per account and a
/// lockout can only ever affect this endpoint for that admin.
pub async fn change_password(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(Redirect::to("/admin/login/").into_response());
    };
    if !user.is_admin {
        return Err(laravel::abort(403));
    }
    let input: ChangePasswordInput = request.parse().unwrap_or(ChangePasswordInput {
        current_password: None,
        password: None,
        password_confirmation: None,
    });
    let current_password = input.current_password.unwrap_or_default();
    let password = input.password.unwrap_or_default();
    let confirmation = input.password_confirmation.unwrap_or_default();
    let user_id = user.id;

    laravel::db::transaction_with_attempts(3, async |_tx| {
        let locked = User::query()
            .filter(User::id.eq(user_id))
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::abort(403))?;
        if !locked.is_admin {
            return Err(laravel::abort(403));
        }
        if !laravel::hash::check(&current_password, &locked.password).await {
            inertia::flash("error", "Current password is incorrect.")?;
            return Ok(Redirect::to("/admin/security/").into_response());
        }
        if let Some(error) = new_password_error(&password, &confirmation) {
            inertia::flash("error", error)?;
            return Ok(Redirect::to("/admin/security/").into_response());
        }
        if password == current_password {
            inertia::flash("error", "New password must be different from the current password.")?;
            return Ok(Redirect::to("/admin/security/").into_response());
        }

        let new_password: laravel::hash::Password = password.as_str().into();
        auth.update_password(&new_password).await?;

        BotAdminSession::query()
            .filter(BotAdminSession::user_id.eq(user_id as i64))
            .delete()
            .await?;
        AdminPasswordReset::query()
            .filter(AdminPasswordReset::user_id.eq(user_id as i64))
            .filter(AdminPasswordReset::used_at.is_null())
            .delete()
            .await?;

        inertia::flash("status", "Password changed. Other devices have been signed out.")?;
        Ok(Redirect::to("/admin/security/").into_response())
    })
    .await
}
