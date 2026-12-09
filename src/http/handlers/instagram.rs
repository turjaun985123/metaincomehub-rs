//! Instagram work: session list, Excel submission with dedup, used-methods
//! API. Ported from `instagram_work/views.py` (zip source).

use std::collections::HashSet;
use std::io::Cursor;

use calamine::{Data, Reader};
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
    GlobalPaymentMethod, SessionColumn, Submission, SubmissionLine, SubmissionPayment, SubmissionSession,
    TelegramProfile, User, UserPaymentMethod,
};
use crate::services::telegram;

const EXCEL_MAX_SIZE: u64 = 10 * 1024 * 1024;
/// Parsed-row cap for one submission workbook (audit S-F4/B-M16):
/// the 10 MB size cap alone admits ~1M tiny rows, each becoming a
/// database row — reject anything past this before anything is stored.
const MAX_PARSED_ROWS: usize = 10_000;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn fmt_date(date: &Date) -> String {
    format!(
        "{} {:02}, {}",
        MONTHS[(date.month() - 1) as usize],
        date.day(),
        date.year()
    )
}

fn fmt_datetime(date: &Date, time: &Time) -> String {
    let hour = time.hour();
    let (hour12, ampm) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!("{} {}:{:02} {}", fmt_date(date), hour12, time.minute(), ampm)
}

fn now_parts() -> (Date, Time) {
    let now = laravel::now();
    (now.date(), now.time())
}

#[derive(Serialize)]
struct SessionView {
    id: i64,
    title: String,
    description: String,
    target_date: String,
    open_datetime: String,
    close_datetime: String,
    is_active: bool,
}

/// Builds the session view with the daily open/close datetimes the
/// original templates render (overnight windows open the day before the
/// target date, matching `index`).
fn session_view(session: &SubmissionSession, target: Date) -> SessionView {
    let overnight = session.open_time > session.close_time;
    let open_date = if overnight {
        target.yesterday().unwrap_or(target)
    } else {
        target
    };
    SessionView {
        id: session.id,
        title: session.title.clone(),
        description: session.description.clone(),
        target_date: fmt_date(&target),
        open_datetime: fmt_datetime(&open_date, &session.open_time),
        close_datetime: fmt_datetime(&target, &session.close_time),
        is_active: session.is_active,
    }
}

/// Source `submission_home`: only active sessions whose window is open now.
pub async fn index(_user: Authenticated<User>) -> laravel::Result<Page> {
    let (today, now_time) = now_parts();
    let sessions = SubmissionSession::query()
        .filter(SubmissionSession::is_active.eq(true))
        .get()
        .await?;
    let mut views = Vec::new();
    for session in &sessions {
        if !session.is_open_at(now_time) {
            continue;
        }
        let target = session.target_date_at(today, now_time);
        views.push(session_view(session, target));
    }
    Ok(inertia::render("Instagram/Home", props! { sessions => views }))
}

async fn used_method_ids(user_id: i64, session_id: i64, target: &Date) -> laravel::Result<HashSet<i64>> {
    let submissions = Submission::query()
        .filter(Submission::session_id.eq(session_id))
        .filter(Submission::target_date.eq(*target))
        .filter(Submission::user_id.eq(user_id))
        .get()
        .await?;
    let mut used = HashSet::new();
    for submission in &submissions {
        let payments = SubmissionPayment::query()
            .filter(SubmissionPayment::submission_id.eq(submission.id))
            .get()
            .await?;
        for payment in payments {
            used.insert(payment.payment_method_id);
        }
    }
    Ok(used)
}

/// Source `get_used_methods` (authenticated branch).
pub async fn used_methods(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let session = SubmissionSession::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let (today, now_time) = now_parts();
    let target = session.target_date_at(today, now_time);
    let used = used_method_ids(user.id as i64, id, &target).await?;
    let mut ids: Vec<i64> = used.into_iter().collect();
    ids.sort_unstable();
    Ok(Response::new(json!({ "used_method_ids": ids }).to_string()).with_header("content-type", "application/json"))
}

#[derive(Serialize)]
struct ColumnView {
    id: i64,
    label: String,
    column_type: String,
    is_required: bool,
}

#[derive(Serialize)]
struct MethodView {
    id: i64,
    global_method_id: i64,
    name: String,
    account_number: String,
    disabled: bool,
}

struct SubmitContext {
    session: SubmissionSession,
    columns: Vec<SessionColumn>,
    target: Date,
}

/// Loads the submit context, or the Closed page (as `Err`) when the
/// session is inactive or outside its window.
async fn submit_context(session_id: i64) -> laravel::Result<std::result::Result<SubmitContext, Page>> {
    let session = SubmissionSession::find(session_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let (today, now_time) = now_parts();
    if !session.is_active || !session.is_open_at(now_time) {
        let target = session.target_date_at(today, now_time);
        let view = session_view(&session, target);
        return Ok(Err(inertia::render("Instagram/Closed", props! { session => view })));
    }
    let columns = SessionColumn::query()
        .filter(SessionColumn::session_id.eq(session_id))
        .order_by(SessionColumn::order.asc())
        .order_by(SessionColumn::column_index.asc())
        .get()
        .await?;
    let target = session.target_date_at(today, now_time);
    Ok(Ok(SubmitContext {
        session,
        columns,
        target,
    }))
}

async fn render_submit(user: &Authenticated<User>, ctx: &SubmitContext, errors: Vec<String>) -> laravel::Result<Page> {
    let used = used_method_ids(user.id as i64, ctx.session.id, &ctx.target).await?;
    let saved = UserPaymentMethod::query()
        .filter(UserPaymentMethod::user_id.eq(user.id as i64))
        .filter(UserPaymentMethod::is_active.eq(true))
        .get()
        .await?;
    let globals = GlobalPaymentMethod::query()
        .filter(GlobalPaymentMethod::is_active.eq(true))
        .get()
        .await?;
    let methods: Vec<MethodView> = saved
        .iter()
        .filter(|m| globals.iter().any(|g| g.id == m.global_method_id))
        .map(|m| MethodView {
            id: m.id,
            global_method_id: m.global_method_id,
            name: globals
                .iter()
                .find(|g| g.id == m.global_method_id)
                .map(|g| g.name.clone())
                .unwrap_or_default(),
            account_number: m.account_number.clone(),
            disabled: used.contains(&m.global_method_id),
        })
        .collect();
    let columns: Vec<ColumnView> = ctx
        .columns
        .iter()
        .map(|c| ColumnView {
            id: c.id,
            label: c.label.clone(),
            column_type: c.column_type.clone(),
            is_required: c.is_required,
        })
        .collect();
    let session = session_view(&ctx.session, ctx.target);
    Ok(inertia::render(
        "Instagram/Submit",
        props! { session, columns, methods, errors, has_existing_payments => !used.is_empty() },
    ))
}

/// Source `submit` (GET): closed page outside the window, else the form.
pub async fn submit_form(user: Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    let ctx = match submit_context(id).await? {
        Ok(ctx) => ctx,
        Err(closed) => return Ok(closed),
    };
    render_submit(&user, &ctx, vec![]).await
}

#[laravel::input]
#[validate(anyone)]
pub struct SubmitInput {
    pub id_count: Option<String>,
    pub excel_file: Option<UploadedFile>,
    pub saved_method_ids: Option<String>,
}

fn cell_string(cell: &Data) -> String {
    match cell {
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            // Integral floats format WITHOUT a decimal suffix (audit
            // B-M8): the report matcher reads OK-list cells with
            // `f.to_string()` ("12345"), so a numeric username stored
            // as "12345.0" could never match and never be paid.
            if f.is_finite() && *f == f.trunc() && f.abs() < 9_007_199_254_740_992.0 {
                format!("{}", *f as i64)
            } else {
                f.to_string()
            }
        }
        Data::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        _ => String::new(),
    }
}

fn cell_falsy(cell: &Data) -> bool {
    match cell {
        Data::Empty => true,
        Data::String(s) => s.is_empty(),
        Data::Int(i) => *i == 0,
        Data::Float(f) => *f == 0.0,
        Data::Bool(b) => !*b,
        _ => false,
    }
}

/// Source `submit` (POST): validate, parse, dedup, save, forward to Telegram.
pub async fn submit_store(
    user: Authenticated<User>,
    telegram_config: Section<Telegram>,
    Params(id): Params<i64>,
    input: laravel::validation::ValidRequest<SubmitInput>,
) -> laravel::Result<Page> {
    let (input, request) = input.into_parts();
    // Source stores REMOTE_ADDR on the submission (views.py: `ip_address`).
    let client_ip = request.ip().to_string();
    let ctx = match submit_context(id).await? {
        Ok(ctx) => ctx,
        Err(closed) => return Ok(closed),
    };
    let mut errors: Vec<String> = Vec::new();

    // Form validation (source SubmissionForm).
    match input.id_count.as_deref().map(str::trim) {
        None | Some("") => errors.push("This field is required.".to_string()),
        Some(raw) => match raw.parse::<i64>() {
            Ok(value) if value >= 1 => {}
            Ok(_) => errors.push("Ensure this value is greater than or equal to 1.".to_string()),
            Err(_) => errors.push("Enter a whole number.".to_string()),
        },
    }
    let file = input.excel_file;
    if let Some(f) = &file {
        let name = f.client_name().to_lowercase();
        if !name.ends_with(".xlsx") && !name.ends_with(".xls") {
            errors.push("Only .xlsx and .xls files are accepted.".to_string());
        }
        if f.size() > EXCEL_MAX_SIZE {
            errors.push("File size must be under 10MB.".to_string());
        }
    } else {
        errors.push("This field is required.".to_string());
    }
    if !errors.is_empty() {
        return render_submit(&user, &ctx, errors).await;
    }
    let file = file.expect("validated above");
    let file_name = file.client_name().to_string();
    let file_bytes = file.bytes().await?;

    // Identity (source: profile username with @, else display name).
    let profile = TelegramProfile::query()
        .filter(TelegramProfile::user_id.eq(user.id as i64))
        .first()
        .await?;
    let telegram_username = match &profile {
        Some(p) if !p.username.is_empty() => {
            let raw = p.username.trim_start_matches('@');
            format!("@{raw}")
        }
        Some(p) => p.display_name(),
        None => String::new(),
    };

    let selected_ids: Vec<i64> = input
        .saved_method_ids
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_default();

    // ── Parse Excel ──────────────────────────────────────────────────
    let workbook = calamine::open_workbook_auto_from_rs(Cursor::new(file_bytes.clone()));
    let Ok(mut workbook) = workbook else {
        return render_submit(
            &user,
            &ctx,
            vec!["Could not read the Excel file. Make sure it is a valid .xlsx or .xls file.".to_string()],
        )
        .await;
    };
    let sheet_name = workbook.sheet_names().first().cloned().unwrap_or_default();
    let Ok(range) = workbook.worksheet_range(&sheet_name) else {
        return render_submit(
            &user,
            &ctx,
            vec!["Could not read the Excel file. Make sure it is a valid .xlsx or .xls file.".to_string()],
        )
        .await;
    };

    let required_count = ctx.columns.iter().filter(|c| c.is_required).count();
    let mut parsed_rows: Vec<(String, serde_json::Map<String, serde_json::Value>)> = Vec::new();
    let mut row_errors: Vec<String> = Vec::new();

    for (index, row) in range.rows().enumerate() {
        let row_idx = index + 1;
        if row.iter().all(cell_falsy) {
            continue;
        }
        if row.len() < required_count {
            row_errors.push(format!(
                "Row {row_idx}: not enough columns (expected at least {required_count})."
            ));
            continue;
        }
        let mut row_map = serde_json::Map::new();
        let mut username_value: Option<String> = None;
        for col in &ctx.columns {
            let idx = col.column_index.max(0) as usize;
            let value = row.get(idx).map(cell_string).unwrap_or_default();
            if col.is_required && value.is_empty() {
                row_errors.push(format!("Row {row_idx}: \"{}\" is required but empty.", col.label));
            }
            if col.column_type == "username" {
                username_value = Some(value.clone());
            }
            row_map.insert(col.label.clone(), json!(value));
        }
        let username = username_value.unwrap_or_else(|| {
            let first = row.first().map(cell_string).unwrap_or_default();
            if first.is_empty() {
                format!("row_{row_idx}")
            } else {
                first
            }
        });
        parsed_rows.push((username, row_map));
    }

    if !row_errors.is_empty() {
        return render_submit(&user, &ctx, row_errors).await;
    }
    if parsed_rows.len() > MAX_PARSED_ROWS {
        return render_submit(
            &user,
            &ctx,
            vec![format!(
                "This workbook has too many rows ({}). At most {MAX_PARSED_ROWS} rows can be submitted at once.",
                parsed_rows.len()
            )],
        )
        .await;
    }

    // ── Dedup + save, atomically (audit P-H5/B-H4b) ─────────────────
    // The session-date's existing usernames come from ONE query (the
    // day's submission ids as a subquery — no per-submission row
    // loads), and the dedup check plus the submission/payment/line
    // creation run inside ONE transaction so two concurrent submits
    // cannot both pass the check with the same usernames.
    let user_id = user.id as i64;
    let (ok_count, dup_count, non_dup_rows) = laravel::db::transaction(async |_tx| {
        let todays_ids = Submission::query()
            .filter(Submission::session_id.eq(ctx.session.id))
            .filter(Submission::target_date.eq(ctx.target))
            .select_column(Submission::id);
        let existing_lines = SubmissionLine::query()
            .filter(SubmissionLine::submission_id.is_in(todays_ids))
            .get()
            .await?;
        let mut existing_usernames: HashSet<String> =
            existing_lines.iter().map(|line| line.username.to_lowercase()).collect();

        let mut submission = create!(Submission {
            session_id: ctx.session.id,
            target_date: ctx.target,
            telegram_username: telegram_username.clone(),
            user_id: Some(user_id),
            id_count: 0,
            uploaded_file_name: file_name.clone(),
            submitted_at: laravel::now(),
            ip_address: Some(client_ip.clone()),
        })
        .await?;

        let used = used_method_ids(user_id, ctx.session.id, &ctx.target).await?;
        if !selected_ids.is_empty() {
            let saved = UserPaymentMethod::query()
                .filter(UserPaymentMethod::user_id.eq(user_id))
                .filter(UserPaymentMethod::is_active.eq(true))
                .get()
                .await?;
            let globals = GlobalPaymentMethod::query()
                .filter(GlobalPaymentMethod::is_active.eq(true))
                .get()
                .await?;
            for method in &saved {
                if selected_ids.contains(&method.id)
                    && globals.iter().any(|g| g.id == method.global_method_id)
                    && !used.contains(&method.global_method_id)
                {
                    create!(SubmissionPayment {
                        submission_id: submission.id,
                        payment_method_id: method.global_method_id,
                        payment_number: method.account_number.clone(),
                        is_global: true,
                    })
                    .await?;
                }
            }
        }

        let mut ok_count: i64 = 0;
        let mut dup_count: i64 = 0;
        let mut seen_in_file: HashSet<String> = HashSet::new();
        let mut non_dup_rows: Vec<(String, serde_json::Map<String, serde_json::Value>)> = Vec::new();
        for row in &parsed_rows {
            let lower = row.0.to_lowercase();
            if existing_usernames.contains(&lower) || seen_in_file.contains(&lower) {
                dup_count += 1;
            } else {
                existing_usernames.insert(lower.clone());
                seen_in_file.insert(lower);
                ok_count += 1;
                non_dup_rows.push(row.clone());
            }
        }
        for (uname, row_map) in &non_dup_rows {
            create!(SubmissionLine {
                submission_id: submission.id,
                username: uname.clone(),
                row_data: serde_json::Value::Object(row_map.clone()),
                is_duplicate: false,
            })
            .await?;
        }
        update!(submission { id_count: ok_count }).await?;
        Ok::<_, laravel::Error>((ok_count, dup_count, non_dup_rows))
    })
    .await?;

    // ── Forward to Telegram (background, source behaviour) ──────────
    if ok_count > 0 {
        let bot_token = telegram_config.bot_token().to_string();
        let group2 = telegram_config.group_chat_id2.clone();
        if !bot_token.is_empty() {
            let (send_bytes, send_name) = if dup_count == 0 {
                (file_bytes, file_name.clone())
            } else {
                let mut workbook_out = rust_xlsxwriter::Workbook::new();
                let worksheet = workbook_out.add_worksheet();
                let mut line_no: u32 = 0;
                for (col_idx, col) in ctx.columns.iter().enumerate() {
                    let _ = worksheet.write_string(line_no, col_idx as u16, col.label.clone());
                }
                line_no += 1;
                for (_, row_map) in &non_dup_rows {
                    for (col_idx, col) in ctx.columns.iter().enumerate() {
                        let value = row_map
                            .get(&col.label)
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let _ = worksheet.write_string(line_no, col_idx as u16, value);
                    }
                    line_no += 1;
                }
                let bytes = workbook_out.save_to_buffer().unwrap_or_default();
                (bytes, format!("filtered_{file_name}"))
            };
            let display_name = profile
                .as_ref()
                .map(|p| p.display_name())
                .unwrap_or_else(|| telegram_username.clone());
            let tg_id = profile.as_ref().map(|p| p.telegram_id);
            let title = ctx.session.title.clone();
            let date_str = ctx.target.to_string();
            laravel::task::spawn(async move {
                telegram::send_excel_to_group(
                    &bot_token,
                    group2.as_deref(),
                    send_bytes,
                    &send_name,
                    &display_name,
                    tg_id,
                    &title,
                    &date_str,
                    ok_count,
                )
                .await;
            });
        }
    }

    Ok(inertia::render(
        "Instagram/Success",
        props! {
            session_title => ctx.session.title.clone(),
            username => telegram_username,
            target_date => fmt_date(&ctx.target),
            total_rows => parsed_rows.len() as i64,
            ok_count,
            duplicate_count => dup_count,
        },
    ))
}
