//! Custom admin — Instagram sessions & submissions: session CRUD with
//! column/pricing inlines, activation toggle, submissions download,
//! payment-report processing, delete-except-last. Ported from
//! `instagram_work/admin.py` (behaviour) into the bespoke panel.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Cursor;

use calamine::Reader;
use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::http::{Response, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil::{Date, Time};
use serde::Serialize;
use serde_json::json;

use crate::config::services::Telegram;
use crate::models::{
    GlobalPaymentMethod, SessionColumn, SessionPricingTier, Submission, SubmissionLine, SubmissionSession,
    TelegramProfile, User,
};
use crate::services::telegram;

/// The OK-list upload cap, mirroring the submission path's
/// `EXCEL_MAX_SIZE` (audit S-F4/B-M16): report uploads previously had
/// no size cap at all.
const EXCEL_MAX_SIZE: u64 = 10 * 1024 * 1024;

pub fn require_admin(user: &Authenticated<User>) -> laravel::Result<()> {
    if user.is_admin {
        Ok(())
    } else {
        Err(laravel::abort(403))
    }
}

fn fmt_date(date: &Date) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{} {:02}, {}",
        MONTHS[(date.month() - 1) as usize],
        date.day(),
        date.year()
    )
}

fn fmt_time(time: &Time) -> String {
    let hour = time.hour();
    let (hour12, ampm) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!("{}:{:02} {}", hour12, time.minute(), ampm)
}

fn today_target(session: &SubmissionSession) -> Date {
    let now = laravel::now();
    session.target_date_at(now.date(), now.time())
}

// ── Sessions ─────────────────────────────────────────────────────────

#[derive(Serialize)]
struct SessionAdminView {
    id: i64,
    title: String,
    description: String,
    is_active: bool,
    is_open: bool,
    open_time: String,
    close_time: String,
    target_date: String,
    target_count: i64,
}

pub async fn sessions_index(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let now = laravel::now();
    let sessions = SubmissionSession::query()
        .order_by(SubmissionSession::id.asc())
        .get()
        .await?;
    let mut views = Vec::with_capacity(sessions.len());
    for session in &sessions {
        let target = session.target_date_at(now.date(), now.time());
        let target_count = Submission::query()
            .filter(Submission::session_id.eq(session.id))
            .filter(Submission::target_date.eq(target))
            .count()
            .await?;
        views.push(SessionAdminView {
            id: session.id,
            title: session.title.clone(),
            description: session.description.clone(),
            is_active: session.is_active,
            is_open: session.is_open_at(now.time()),
            open_time: fmt_time(&session.open_time),
            close_time: fmt_time(&session.close_time),
            target_date: fmt_date(&target),
            target_count: target_count as i64,
        });
    }
    Ok(inertia::render("Admin/Sessions", props! { sessions => views }))
}

/// Source toggle view: flip is_active, flash the started/stopped message.
/// Audit B-M9: compare-and-swap flip, so concurrent clicks each flip
/// exactly once instead of both writing the same value.
pub async fn session_toggle(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    for _ in 0..5 {
        let session = SubmissionSession::find(id).await?.ok_or_else(|| laravel::abort(404))?;
        let value = !session.is_active;
        let title = session.title.clone();
        let flipped = update!(SubmissionSession::query()
            .filter(SubmissionSession::id.eq(id))
            .filter(SubmissionSession::is_active.eq(session.is_active)) {
            is_active: value,
        })
        .await?;
        if flipped > 0 {
            let status = if value { "started" } else { "stopped (emergency)" };
            inertia::flash("status", format!("Session \"{title}\" has been {status}."))?;
            return Ok(Redirect::to("/admin/sessions/").into_response());
        }
    }
    inertia::flash("error", "Session changed — try again.")?;
    Ok(Redirect::to("/admin/sessions/").into_response())
}

#[derive(Serialize)]
struct ColumnFormView {
    column_type: String,
    label: String,
    column_index: i64,
    is_required: bool,
    order: i64,
}

#[derive(Serialize)]
struct TierFormView {
    min_count: i64,
    max_count: Option<i64>,
    price_per_ok: String,
}

#[derive(Serialize)]
struct SessionFormView {
    id: Option<i64>,
    title: String,
    description: String,
    open_time: String,
    close_time: String,
    is_active: bool,
    columns: Vec<ColumnFormView>,
    tiers: Vec<TierFormView>,
}

async fn session_form_view(session: &SubmissionSession) -> laravel::Result<SessionFormView> {
    let columns = SessionColumn::query()
        .filter(SessionColumn::session_id.eq(session.id))
        .order_by(SessionColumn::order.asc())
        .order_by(SessionColumn::column_index.asc())
        .get()
        .await?;
    let tiers = SessionPricingTier::query()
        .filter(SessionPricingTier::session_id.eq(session.id))
        .order_by(SessionPricingTier::min_count.asc())
        .get()
        .await?;
    Ok(SessionFormView {
        id: Some(session.id),
        title: session.title.clone(),
        description: session.description.clone(),
        open_time: format!("{:02}:{:02}", session.open_time.hour(), session.open_time.minute()),
        close_time: format!("{:02}:{:02}", session.close_time.hour(), session.close_time.minute()),
        is_active: session.is_active,
        columns: columns
            .iter()
            .map(|c| ColumnFormView {
                column_type: c.column_type.clone(),
                label: c.label.clone(),
                column_index: c.column_index,
                is_required: c.is_required,
                order: c.order,
            })
            .collect(),
        tiers: tiers
            .iter()
            .map(|t| TierFormView {
                min_count: t.min_count,
                max_count: t.max_count,
                price_per_ok: t.price_per_ok.to_string(),
            })
            .collect(),
    })
}

pub async fn session_create_form(user: Authenticated<User>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let view = SessionFormView {
        id: None,
        title: String::new(),
        description: String::new(),
        open_time: "09:00".to_string(),
        close_time: "17:00".to_string(),
        is_active: true,
        columns: vec![],
        tiers: vec![],
    };
    Ok(inertia::render("Admin/SessionEdit", props! { session => view }))
}

pub async fn session_edit_form(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let session = SubmissionSession::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let view = session_form_view(&session).await?;
    Ok(inertia::render("Admin/SessionEdit", props! { session => view }))
}

#[laravel::input]
pub struct SessionFormInput {
    pub title: Option<String>,
    pub description: Option<String>,
    pub open_time: Option<String>,
    pub close_time: Option<String>,
    pub is_active: Option<String>,
    pub columns_json: Option<String>,
    pub tiers_json: Option<String>,
}

fn parse_time(raw: Option<&str>, fallback: Time) -> Time {
    let Some(raw) = raw else { return fallback };
    let mut parts = raw.trim().split(':');
    let (Ok(h), Ok(m)) = (
        parts.next().unwrap_or("0").parse::<i8>(),
        parts.next().unwrap_or("0").parse::<i8>(),
    ) else {
        return fallback;
    };
    Time::new(h, m.clamp(0, 59), 0, 0).unwrap_or(fallback)
}

/// Parse + validate the session `tiers_json` payload. Counts stay
/// integral (they count discrete OKs — there is no K unit here), but
/// the price per OK follows the same money rule as coin tiers (user
/// order 2026-12-09): up to 6 decimal places, never silently rounded.
fn parse_session_tier_inputs(raw: Option<&str>) -> Result<Vec<(i64, Option<i64>, laravel::numeric::Decimal)>, String> {
    use laravel::numeric::Decimal;
    let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
        return Ok(vec![]);
    };
    // Malformed JSON is a validation error, never an empty list
    // (audit B-M12): the save replaces children wholesale, so a
    // silently-empty parse would delete every existing tier.
    let tiers: Vec<serde_json::Value> =
        serde_json::from_str(raw).map_err(|_| "Tiers payload is not valid JSON.".to_string())?;
    let mut parsed = Vec::with_capacity(tiers.len());
    for (i, tier) in tiers.iter().enumerate() {
        let n = i + 1;
        let price_text = match &tier["price_per_ok"] {
            serde_json::Value::String(s) if !s.trim().is_empty() => s.trim().to_string(),
            serde_json::Value::Number(num) => num.to_string(),
            _ => return Err(format!("Tier {n}: the price per OK is required.")),
        };
        let price: Decimal = price_text
            .parse()
            .map_err(|_| format!("Tier {n}: the price per OK must be a number."))?;
        if price.fractional_digit_count() > 6 {
            return Err(format!("Tier {n}: the price per OK supports up to 6 decimal places."));
        }
        if price < Decimal::default() {
            return Err(format!("Tier {n}: the price per OK cannot be negative."));
        }
        parsed.push((
            tier["min_count"].as_i64().unwrap_or(0),
            tier["max_count"].as_i64(),
            price,
        ));
    }
    Ok(parsed)
}

/// Parse + validate the session `columns_json` payload. Like tiers,
/// a malformed payload is an error (audit B-M12), never an empty list.
fn parse_column_inputs(raw: Option<&str>) -> Result<Vec<serde_json::Value>, String> {
    let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
        return Ok(vec![]);
    };
    serde_json::from_str(raw).map_err(|_| "Columns payload is not valid JSON.".to_string())
}

async fn save_session_children(
    session_id: i64,
    tiers: &[(i64, Option<i64>, laravel::numeric::Decimal)],
    columns: &[serde_json::Value],
) -> laravel::Result<()> {
    // Set-based deletes (audit P-M5), not one DELETE per row.
    SessionColumn::query()
        .filter(SessionColumn::session_id.eq(session_id))
        .delete()
        .await?;
    SessionPricingTier::query()
        .filter(SessionPricingTier::session_id.eq(session_id))
        .delete()
        .await?;
    for column in columns {
        create!(SessionColumn {
            session_id,
            column_type: column["column_type"].as_str().unwrap_or("text").to_string(),
            label: column["label"].as_str().unwrap_or_default().to_string(),
            column_index: column["column_index"].as_i64().unwrap_or(0),
            is_required: column["is_required"].as_bool().unwrap_or(false),
            order: column["order"].as_i64().unwrap_or(0),
        })
        .await?;
    }
    for (min_count, max_count, price_per_ok) in tiers {
        create!(SessionPricingTier {
            session_id,
            min_count: *min_count,
            max_count: *max_count,
            price_per_ok: price_per_ok.clone(),
        })
        .await?;
    }
    Ok(())
}

pub async fn session_store(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: SessionFormInput = request.parse()?;
    let title = input.title.clone().unwrap_or_default().trim().to_string();
    if title.is_empty() {
        inertia::flash("error", "Session title is required.")?;
        return Ok(Redirect::to("/admin/sessions/new/").into_response());
    }
    let tiers = match parse_session_tier_inputs(input.tiers_json.as_deref()) {
        Ok(tiers) => tiers,
        Err(message) => {
            inertia::flash("error", message)?;
            return Ok(Redirect::to("/admin/sessions/new/").into_response());
        }
    };
    let columns = match parse_column_inputs(input.columns_json.as_deref()) {
        Ok(columns) => columns,
        Err(message) => {
            inertia::flash("error", message)?;
            return Ok(Redirect::to("/admin/sessions/new/").into_response());
        }
    };
    let session = create!(SubmissionSession {
        title,
        description: input.description.clone().unwrap_or_default(),
        open_time: parse_time(input.open_time.as_deref(), Time::new(9, 0, 0, 0).expect("time")),
        close_time: parse_time(input.close_time.as_deref(), Time::new(17, 0, 0, 0).expect("time")),
        is_active: input.is_active.as_deref() == Some("true"),
    })
    .await?;
    save_session_children(session.id, &tiers, &columns).await?;
    inertia::flash("status", "Session created.")?;
    Ok(Redirect::to("/admin/sessions/").into_response())
}

pub async fn session_update(
    user: Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    require_admin(&user)?;
    let mut session = SubmissionSession::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let input: SessionFormInput = request.parse()?;
    let title = input.title.clone().unwrap_or_default().trim().to_string();
    if title.is_empty() {
        inertia::flash("error", "Session title is required.")?;
        return Ok(Redirect::to(format!("/admin/sessions/{id}/edit/")).into_response());
    }
    let tiers = match parse_session_tier_inputs(input.tiers_json.as_deref()) {
        Ok(tiers) => tiers,
        Err(message) => {
            inertia::flash("error", message)?;
            return Ok(Redirect::to(format!("/admin/sessions/{id}/edit/")).into_response());
        }
    };
    let columns = match parse_column_inputs(input.columns_json.as_deref()) {
        Ok(columns) => columns,
        Err(message) => {
            inertia::flash("error", message)?;
            return Ok(Redirect::to(format!("/admin/sessions/{id}/edit/")).into_response());
        }
    };
    let (open_fallback, close_fallback) = (session.open_time, session.close_time);
    update!(session {
        title,
        description: input.description.clone().unwrap_or_default(),
        open_time: parse_time(input.open_time.as_deref(), open_fallback),
        close_time: parse_time(input.close_time.as_deref(), close_fallback),
        is_active: input.is_active.as_deref() == Some("true"),
    })
    .await?;
    save_session_children(id, &tiers, &columns).await?;
    inertia::flash("status", "Session updated.")?;
    Ok(Redirect::to("/admin/sessions/").into_response())
}

pub async fn session_delete(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    require_admin(&user)?;
    let session = SubmissionSession::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    save_session_children(id, &[], &[]).await?;
    session.delete().await?;
    inertia::flash("status", "Session deleted.")?;
    Ok(Redirect::to("/admin/sessions/").into_response())
}

// ── Submissions ──────────────────────────────────────────────────────

#[derive(Serialize)]
struct SubmissionAdminView {
    id: i64,
    username: String,
    session_title: String,
    target_date: String,
    id_count: i64,
    ok_count: i64,
    row_count: i64,
    submitted_at: String,
}

#[laravel::query]
pub struct SubmissionsQuery {
    pub session_id: Option<i64>,
    pub q: Option<String>,
}

pub async fn submissions_index(
    user: Authenticated<User>,
    Query(query): Query<SubmissionsQuery>,
) -> laravel::Result<Page> {
    require_admin(&user)?;
    let mut builder = Submission::query();
    if let Some(session_id) = query.session_id {
        builder = builder.filter(Submission::session_id.eq(session_id));
    }
    // The username filter runs in SQL BEFORE the 200-row cap (audit
    // P-M4): filtering the capped page in memory silently missed
    // matches older than the newest 200 submissions.
    if let Some(q) = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        builder = builder.filter(Submission::telegram_username.contains(q));
    }
    let all = builder.order_by(Submission::id.desc()).limit(200).get().await?;
    let sessions = SubmissionSession::query().get().await?;
    let mut views = Vec::with_capacity(all.len());
    for submission in &all {
        let row_count = SubmissionLine::query()
            .filter(SubmissionLine::submission_id.eq(submission.id))
            .count()
            .await?;
        views.push(SubmissionAdminView {
            id: submission.id,
            username: submission.telegram_username.clone(),
            session_title: sessions
                .iter()
                .find(|s| s.id == submission.session_id)
                .map(|s| s.title.clone())
                .unwrap_or_default(),
            target_date: fmt_date(&submission.target_date),
            id_count: submission.id_count,
            ok_count: submission.ok_count,
            row_count: row_count as i64,
            submitted_at: telegram::fmt_timestamp(&submission.submitted_at, "%b %d, %Y %H:%M"),
        });
    }
    let session_options: Vec<serde_json::Value> = sessions
        .iter()
        .map(|s| json!({ "id": s.id, "title": s.title }))
        .collect();
    Ok(inertia::render(
        "Admin/Submissions",
        props! {
            submissions => views,
            sessions => session_options,
            session_id => query.session_id,
            q => query.q.unwrap_or_default(),
            total_count => Submission::query().count().await?,
        },
    ))
}

#[laravel::input]
pub struct KeepLastInput {
    pub keep_last: Option<String>,
    pub session_id: Option<String>,
}

/// Source `delete_all_except_last`: keep the newest N submissions
/// (optionally within one session), delete the rest with their rows
/// and payments.
pub async fn submissions_delete_except_last(user: Authenticated<User>, request: Request) -> laravel::Result<Response> {
    require_admin(&user)?;
    let input: KeepLastInput = request.parse()?;
    let keep_last: i64 = input.keep_last.as_deref().and_then(|v| v.parse().ok()).unwrap_or(-1);
    if keep_last < 0 {
        inertia::flash("error", "Please enter a non-negative integer.")?;
        return Ok(Redirect::to("/admin/submissions/").into_response());
    }
    let session_filter: Option<i64> = input.session_id.as_deref().and_then(|v| v.parse().ok());

    // Audit P-M5: ids only (not whole rows), then set-based deletes
    // in FK order with chunked IN lists, in one transaction — the
    // old path issued one DELETE per submission, line and payment.
    let mut builder = Submission::query();
    if let Some(session_id) = session_filter {
        builder = builder.filter(Submission::session_id.eq(session_id));
    }
    let all_ids: Vec<i64> = builder.order_by(Submission::id.desc()).pluck(Submission::id).await?;
    let total = all_ids.len() as i64;
    if total <= keep_last {
        inertia::flash(
            "error",
            format!("There are only {total} submissions. Nothing to delete."),
        )?;
        return Ok(Redirect::to("/admin/submissions/").into_response());
    }
    let doomed: Vec<i64> = all_ids.into_iter().skip(keep_last as usize).collect();
    let deleted = laravel::db::transaction(async |_tx| {
        let mut deleted = 0;
        for chunk in doomed.chunks(500) {
            SubmissionLine::query()
                .filter(SubmissionLine::submission_id.is_in(chunk))
                .delete()
                .await?;
            crate::models::SubmissionPayment::query()
                .filter(crate::models::SubmissionPayment::submission_id.is_in(chunk))
                .delete()
                .await?;
            deleted += Submission::query().filter(Submission::id.is_in(chunk)).delete().await?;
        }
        Ok(deleted)
    })
    .await?;
    inertia::flash(
        "status",
        format!("Successfully deleted {deleted} old submissions (kept last {keep_last})."),
    )?;
    Ok(Redirect::to("/admin/submissions/").into_response())
}

// ── Download + process report (pick-date flows) ─────────────────────

#[laravel::query]
pub struct PickDateQuery {
    pub date: Option<String>,
}

fn parse_date(raw: Option<&str>, fallback: Date) -> Date {
    raw.and_then(|s| s.parse().ok()).unwrap_or(fallback)
}

async fn pick_date_page(session: &SubmissionSession, mode: &str) -> Page {
    let target = today_target(session);
    inertia::render(
        "Admin/PickDate",
        props! {
            session => json!({ "id": session.id, "title": session.title }),
            today => target.to_string(),
            mode => mode.to_string(),
        },
    )
}

pub async fn download_page(
    user: Authenticated<User>,
    Params(id): Params<i64>,
    Query(query): Query<PickDateQuery>,
) -> laravel::Result<Response> {
    require_admin(&user)?;
    let session = SubmissionSession::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    if query.date.is_none() {
        return Ok(pick_date_page(&session, "download").await.into_response());
    }
    let target = parse_date(query.date.as_deref(), today_target(&session));
    let bytes = match build_download_workbook(&session, &target).await {
        Ok(bytes) => bytes,
        Err(_) => {
            inertia::flash("error", "Could not build the workbook.")?;
            return Ok(Redirect::to(format!("/admin/sessions/{id}/download/")).into_response());
        }
    };
    let Some(bytes) = bytes else {
        inertia::flash("error", "No columns defined for this session.")?;
        return Ok(Redirect::to(format!("/admin/sessions/{id}/download/")).into_response());
    };
    let filename = format!("{}_{}_usernames_only.xlsx", session.title, target);
    Ok(Response::new(bytes)
        .with_header(
            "content-type",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        )
        .with_header("content-disposition", format!("attachment; filename=\"{filename}\"")))
}

/// Source download view: one workbook of every submitted row for the
/// date; usernames repeated across submissions are highlighted.
async fn build_download_workbook(session: &SubmissionSession, target: &Date) -> laravel::Result<Option<Vec<u8>>> {
    let columns = SessionColumn::query()
        .filter(SessionColumn::session_id.eq(session.id))
        .order_by(SessionColumn::order.asc())
        .order_by(SessionColumn::column_index.asc())
        .get()
        .await?;
    if columns.is_empty() {
        return Ok(None);
    }
    let submissions = Submission::query()
        .filter(Submission::session_id.eq(session.id))
        .filter(Submission::target_date.eq(*target))
        .order_by(Submission::id.asc())
        .get()
        .await?;

    let header_format = rust_xlsxwriter::Format::new()
        .set_bold()
        .set_font_color("FFFFFF")
        .set_background_color("1F4E79")
        .set_align(rust_xlsxwriter::FormatAlign::Center);
    let dup_format = rust_xlsxwriter::Format::new().set_background_color("FFD7D7");

    // Workbook write failures propagate as errors (audit B-M15) —
    // the handler flashes an error instead of the request panicking.
    let xlsx_err = |e: rust_xlsxwriter::XlsxError| laravel::Error::msg(e.to_string());
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Submissions").map_err(xlsx_err)?;
    let mut widths: Vec<usize> = columns.iter().map(|c| c.label.len()).collect();
    for (ci, column) in columns.iter().enumerate() {
        sheet
            .write_string_with_format(0, ci as u16, column.label.clone(), &header_format)
            .map_err(xlsx_err)?;
    }

    // Batch-load every submission's lines in chunked `is_in` queries
    // (audit P-M8; was one query per submission), preserving the
    // per-submission line order the workbook renders.
    let submission_ids: Vec<i64> = submissions.iter().map(|submission| submission.id).collect();
    let mut lines_by_submission: std::collections::HashMap<i64, Vec<SubmissionLine>> =
        std::collections::HashMap::new();
    for chunk in submission_ids.chunks(500) {
        let lines = SubmissionLine::query()
            .filter(SubmissionLine::submission_id.is_in(chunk.to_vec()))
            .order_by(SubmissionLine::id.asc())
            .get()
            .await?;
        for line in lines {
            lines_by_submission.entry(line.submission_id).or_default().push(line);
        }
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut row_num: u32 = 1;
    for submission in &submissions {
        let empty: Vec<SubmissionLine> = Vec::new();
        let lines = lines_by_submission.get(&submission.id).unwrap_or(&empty);
        for line in lines {
            let lower = line.username.to_lowercase();
            let dup = seen.contains(&lower);
            seen.insert(lower);
            for (ci, column) in columns.iter().enumerate() {
                let value = line
                    .row_data
                    .get(&column.label)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                widths[ci] = widths[ci].max(value.len());
                if dup {
                    sheet
                        .write_string_with_format(row_num, ci as u16, value, &dup_format)
                        .map_err(xlsx_err)?;
                } else {
                    sheet.write_string(row_num, ci as u16, value).map_err(xlsx_err)?;
                }
            }
            row_num += 1;
        }
    }
    for (ci, width) in widths.iter().enumerate() {
        sheet
            .set_column_width(ci as u16, (*width + 4).min(40) as f64)
            .map_err(xlsx_err)?;
    }
    Ok(Some(workbook.save_to_buffer().map_err(xlsx_err)?))
}

pub async fn report_page(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    require_admin(&user)?;
    let session = SubmissionSession::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    Ok(pick_date_page(&session, "report").await)
}

#[laravel::input]
#[validate(anyone)]
pub struct ReportInput {
    pub ok_file: Option<UploadedFile>,
    pub target_date: Option<String>,
}

/// Source process-report view: match an OK list (.txt lines or .xlsx
/// cells) against the date's rows, set is_ok/ok_count, pay by pricing
/// tier, send each earner a Telegram payment report, and return the
/// payment-report workbook as the download.
pub async fn report_process(
    user: Authenticated<User>,
    telegram_config: Section<Telegram>,
    Params(id): Params<i64>,
    laravel::validation::Valid(input): laravel::validation::Valid<ReportInput>,
) -> laravel::Result<Response> {
    require_admin(&user)?;
    let session = SubmissionSession::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let back = format!("/admin/sessions/{id}/report/");
    let Some(file) = input.ok_file else {
        inertia::flash("error", "Please upload a file.")?;
        return Ok(Redirect::to(back).into_response());
    };
    if file.size() > EXCEL_MAX_SIZE {
        inertia::flash("error", "File size must be under 10MB.")?;
        return Ok(Redirect::to(back).into_response());
    }
    let target = parse_date(input.target_date.as_deref(), today_target(&session));
    let file_name = file.client_name().to_lowercase();
    let bytes = file.bytes().await?;

    let mut ok_usernames: HashSet<String> = HashSet::new();
    if file_name.ends_with(".txt") {
        let text = String::from_utf8_lossy(&bytes);
        for line in text.lines() {
            let name = line.trim();
            if !name.is_empty() {
                ok_usernames.insert(name.to_lowercase());
            }
        }
    } else if file_name.ends_with(".xlsx") {
        let Ok(mut workbook) = calamine::open_workbook_auto_from_rs(Cursor::new(bytes)) else {
            inertia::flash("error", "Could not read the Excel file.")?;
            return Ok(Redirect::to(back).into_response());
        };
        let sheet_name = workbook.sheet_names().first().cloned().unwrap_or_default();
        // An unreadable sheet ABORTS the run (audit B-H7): falling
        // through with an empty OK set would reset every mark and
        // still report success. Mirror the submission path's error.
        let Ok(range) = workbook.worksheet_range(&sheet_name) else {
            inertia::flash("error", "Could not read the Excel file.")?;
            return Ok(Redirect::to(back).into_response());
        };
        for row in range.rows() {
            for cell in row {
                let value = match cell {
                    calamine::Data::String(s) => s.trim().to_string(),
                    calamine::Data::Int(i) => i.to_string(),
                    calamine::Data::Float(f) => f.to_string(),
                    _ => String::new(),
                };
                if !value.is_empty() {
                    ok_usernames.insert(value.to_lowercase());
                }
            }
        }
    } else {
        inertia::flash("error", "Only .txt or .xlsx files are accepted.")?;
        return Ok(Redirect::to(back).into_response());
    }

    // Reset, then re-mark (re-processing is idempotent, like the
    // source) — set-based (audit P-H3): the date's rows are loaded
    // ONCE, the reset is one UPDATE, the re-mark is one UPDATE over
    // the matched row ids, and each submission's ok_count is
    // recomputed from the grouped in-memory counts below (the
    // aggregation loop writes every submission's count, zero
    // included, so the end state matches the old per-row flow).
    let submissions = Submission::query()
        .filter(Submission::session_id.eq(session.id))
        .filter(Submission::target_date.eq(target))
        .order_by(Submission::id.asc())
        .get()
        .await?;
    let submission_ids: Vec<i64> = submissions.iter().map(|s| s.id).collect();
    let all_lines = SubmissionLine::query()
        .filter(SubmissionLine::submission_id.is_in(submission_ids.clone()))
        .get()
        .await?;
    let mut lines_by_submission: HashMap<i64, Vec<&SubmissionLine>> = HashMap::new();
    for line in &all_lines {
        lines_by_submission.entry(line.submission_id).or_default().push(line);
    }
    update!(SubmissionLine::query().filter(SubmissionLine::submission_id.is_in(submission_ids.clone())) {
        is_ok: false,
    })
    .await?;
    let ok_line_ids: Vec<i64> = all_lines
        .iter()
        .filter(|line| ok_usernames.contains(&line.username.trim().to_lowercase()))
        .map(|line| line.id)
        .collect();
    update!(SubmissionLine::query().filter(SubmissionLine::id.is_in(ok_line_ids)) {
        is_ok: true,
    })
    .await?;

    // Aggregate per telegram_username: payments (number -> method names,
    // first-seen order) and OK counts; remember chat ids for reports.
    struct UserAgg {
        payments: Vec<(String, String)>, // (number, method name)
        ok_count: i64,
        chat_id: Option<i64>,
    }
    let mut users: BTreeMap<String, UserAgg> = BTreeMap::new();
    // Workbook columns come from the ACTIVE methods, but payment method
    // names are resolved against every method: the source builds its
    // per-user payment map from all payments regardless of the method's
    // active flag, so a since-deactivated method still appears by name
    // in the user's Telegram report.
    let all_methods = GlobalPaymentMethod::query()
        .order_by(GlobalPaymentMethod::name.asc())
        .get()
        .await?;
    let method_names: Vec<String> = all_methods
        .iter()
        .filter(|g| g.is_active)
        .map(|g| g.name.clone())
        .collect();

    for submission in &submissions {
        let entry = users.entry(submission.telegram_username.clone()).or_insert(UserAgg {
            payments: vec![],
            ok_count: 0,
            chat_id: None,
        });
        // The source's username -> chat map is overwritten per
        // submission, so the last submission's profile wins.
        if let Some(uid) = submission.user_id
            && let Some(profile) = TelegramProfile::query()
                .filter(TelegramProfile::user_id.eq(uid))
                .first()
                .await?
        {
            entry.chat_id = Some(profile.telegram_id);
        }
        let payments = crate::models::SubmissionPayment::query()
            .filter(crate::models::SubmissionPayment::submission_id.eq(submission.id))
            .get()
            .await?;
        for payment in &payments {
            let method_name = all_methods
                .iter()
                .find(|g| g.id == payment.payment_method_id)
                .map(|g| g.name.clone())
                .unwrap_or_default();
            let pair = (payment.payment_number.clone(), method_name);
            if !entry.payments.contains(&pair) {
                entry.payments.push(pair);
            }
        }
        let sub_ok: i64 = lines_by_submission
            .get(&submission.id)
            .map(|lines| {
                lines
                    .iter()
                    .filter(|line| ok_usernames.contains(&line.username.trim().to_lowercase()))
                    .count() as i64
            })
            .unwrap_or(0);
        entry.ok_count += sub_ok;
        if let Some(mut fresh) = Submission::find(submission.id).await? {
            update!(fresh { ok_count: sub_ok }).await?;
        }
    }

    // Pricing: highest tier whose min_count the OK count reaches.
    let tiers = SessionPricingTier::query()
        .filter(SessionPricingTier::session_id.eq(session.id))
        .order_by(SessionPricingTier::min_count.asc())
        .get()
        .await?;
    let price_for = |count: i64| -> laravel::numeric::Decimal {
        let mut price = laravel::numeric::Decimal::default();
        for tier in &tiers {
            if count >= tier.min_count {
                price = tier.price_per_ok.clone();
            }
        }
        price
    };

    // Payment-report workbook (users sorted by username, as the
    // source's `sorted(user_map)`).
    let mut report_rows: Vec<PaymentReportRow> = Vec::new();
    for (username, agg) in &users {
        let rate = price_for(agg.ok_count);
        let total = rate.clone() * laravel::numeric::Decimal::from(agg.ok_count);
        // method name -> numbers (first-seen order)
        let mut by_method: Vec<(String, Vec<String>)> = Vec::new();
        for (number, method) in &agg.payments {
            if let Some(slot) = by_method.iter_mut().find(|(m, _)| m == method) {
                if !slot.1.contains(number) {
                    slot.1.push(number.clone());
                }
            } else {
                by_method.push((method.clone(), vec![number.clone()]));
            }
        }
        let method_cells = method_names
            .iter()
            .map(|name| {
                by_method
                    .iter()
                    .find(|(m, _)| m == name)
                    .map(|(_, nums)| nums.join(", "))
                    .unwrap_or_default()
            })
            .collect();
        report_rows.push(PaymentReportRow {
            username: username.clone(),
            method_cells,
            ok_count: agg.ok_count,
            rate,
            total,
        });
    }
    let report_bytes = match payment_report_workbook(&method_names, &report_rows) {
        Ok(bytes) => bytes,
        Err(_) => {
            inertia::flash("error", "Could not build the payment report.")?;
            return Ok(Redirect::to(back).into_response());
        }
    };

    // Telegram payment reports to earners.
    let bot_token = telegram_config.bot_token().to_string();
    if !bot_token.is_empty() {
        let mut sent = 0;
        for agg in users.values() {
            if agg.ok_count > 0
                && let Some(chat_id) = agg.chat_id
            {
                let rate = price_for(agg.ok_count);
                let total = rate.clone() * laravel::numeric::Decimal::from(agg.ok_count);
                let payments: Vec<(String, String)> = agg
                    .payments
                    .iter()
                    .map(|(number, method)| (method.clone(), number.clone()))
                    .collect();
                if telegram::send_user_payment_report(
                    &bot_token,
                    chat_id,
                    &session.title,
                    &target.to_string(),
                    agg.ok_count,
                    // The source formats both amounts with `:.2f`.
                    &rate.round(2).to_string(),
                    &total.round(2).to_string(),
                    &payments,
                )
                .await
                {
                    sent += 1;
                }
            }
        }
        if sent > 0 {
            // The source flashes this success message. Django messages
            // survive the download response and surface on the next
            // admin page; the Inertia flash handoff does the same.
            inertia::flash(
                "status",
                format!("Payment reports sent to {sent} user(s) via Telegram."),
            )?;
        }
    }

    let filename = format!("{}_{}_payment_report.xlsx", session.title, target);
    Ok(Response::new(report_bytes)
        .with_header(
            "content-type",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        )
        .with_header("content-disposition", format!("attachment; filename=\"{filename}\"")))
}

/// One user's row in the payment-report workbook.
struct PaymentReportRow {
    username: String,
    /// One cell per active payment method (column order), numbers
    /// joined with ", " as the source writes them.
    method_cells: Vec<String>,
    ok_count: i64,
    rate: laravel::numeric::Decimal,
    total: laravel::numeric::Decimal,
}

/// Python `str(float)` shape, for column-width maths only: integral
/// floats keep a trailing `.0` (`5.0`), everything else uses the
/// shortest round-trip form.
fn py_float_str(value: f64) -> String {
    let text = value.to_string();
    if !value.is_finite() || text.contains(['.', 'e', 'E']) {
        text
    } else {
        format!("{text}.0")
    }
}

/// The source's payment-report workbook: sheet "Payment Report", bold
/// black headers centred on fill 1F4E79, one column per active payment
/// method, and Total OK / Rate/OK / Total Payment written as NUMERIC
/// cells (the source writes int/float values, not text). The white
/// fill lands on Excel rows 2, 4, 6, … (every even row, header
/// excluded) exactly as the source's `row_num % 2 == 0` does. Column
/// widths are the longest cell + 4, capped at 35.
fn payment_report_workbook(method_names: &[String], rows: &[PaymentReportRow]) -> laravel::Result<Vec<u8>> {
    // Write failures propagate (audit B-M15): the handler flashes an
    // error instead of panicking or serving a zero-byte 200 file.
    let xlsx_err = |e: rust_xlsxwriter::XlsxError| laravel::Error::msg(e.to_string());
    let header_format = rust_xlsxwriter::Format::new()
        .set_bold()
        .set_font_color("000000")
        .set_background_color("1F4E79")
        .set_align(rust_xlsxwriter::FormatAlign::Center);
    let zebra = rust_xlsxwriter::Format::new().set_background_color("FFFFFF");
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Payment Report").map_err(xlsx_err)?;
    let mut headers = vec!["Telegram Username".to_string()];
    headers.extend(method_names.iter().cloned());
    headers.extend([
        "Total OK".to_string(),
        "Rate/OK".to_string(),
        "Total Payment".to_string(),
    ]);
    for (ci, header) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(0, ci as u16, header.clone(), &header_format)
            .map_err(xlsx_err)?;
    }
    let mut widths: Vec<usize> = headers.iter().map(|h| h.len()).collect();
    for (index, row) in rows.iter().enumerate() {
        // Sheet row 1 is the first data row (Excel row 2).
        let sheet_row = (index + 1) as u32;
        let filled = !sheet_row.is_multiple_of(2);
        let mut cells: Vec<String> = vec![row.username.clone()];
        cells.extend(row.method_cells.iter().cloned());
        for (ci, value) in cells.iter().enumerate() {
            widths[ci] = widths[ci].max(value.len());
            if filled {
                sheet
                    .write_string_with_format(sheet_row, ci as u16, value.clone(), &zebra)
                    .map_err(xlsx_err)?;
            } else {
                sheet
                    .write_string(sheet_row, ci as u16, value.clone())
                    .map_err(xlsx_err)?;
            }
        }
        let numbers = [
            (row.ok_count as f64, row.ok_count.to_string()),
            (
                row.rate.to_f64().unwrap_or_default(),
                py_float_str(row.rate.to_f64().unwrap_or_default()),
            ),
            (
                row.total.to_f64().unwrap_or_default(),
                py_float_str(row.total.to_f64().unwrap_or_default()),
            ),
        ];
        for (offset, (value, text)) in numbers.iter().enumerate() {
            let ci = 1 + method_names.len() + offset;
            widths[ci] = widths[ci].max(text.len());
            if filled {
                sheet
                    .write_number_with_format(sheet_row, ci as u16, *value, &zebra)
                    .map_err(xlsx_err)?;
            } else {
                sheet.write_number(sheet_row, ci as u16, *value).map_err(xlsx_err)?;
            }
        }
    }
    for (ci, width) in widths.iter().enumerate() {
        sheet
            .set_column_width(ci as u16, (*width + 4).min(35) as f64)
            .map_err(xlsx_err)?;
    }
    workbook.save_to_buffer().map_err(xlsx_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payment_report_workbook_writes_numeric_money_cells() {
        // The source writes the Total OK / Rate/OK / Total Payment
        // cells as numbers (int/float), not text.
        let rows = vec![PaymentReportRow {
            username: "@worker".to_string(),
            method_cells: vec!["01700000000".to_string()],
            ok_count: 2,
            rate: "2.50".parse().expect("decimal"),
            total: "5.00".parse().expect("decimal"),
        }];
        let bytes = payment_report_workbook(&["bKash".to_string()], &rows).expect("workbook builds");
        let mut workbook = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(bytes)).expect("workbook");
        let range = workbook.worksheet_range("Payment Report").expect("sheet");
        let rows: Vec<_> = range.rows().collect();
        assert_eq!(rows[0][0], calamine::Data::String("Telegram Username".to_string()));
        assert_eq!(rows[1][0], calamine::Data::String("@worker".to_string()));
        assert_eq!(rows[1][1], calamine::Data::String("01700000000".to_string()));
        assert_eq!(rows[1][2], calamine::Data::Float(2.0));
        assert_eq!(rows[1][3], calamine::Data::Float(2.5));
        assert_eq!(rows[1][4], calamine::Data::Float(5.0));
    }
}
