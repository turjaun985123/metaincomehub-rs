use std::sync::Mutex;

use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::civil::Time;
use serde_json::json;

use app::models::{
    GlobalPaymentMethod, ProcessedReport, SessionColumn, SessionPricingTier, Submission, SubmissionLine,
    SubmissionPayment, SubmissionSession, TelegramProfile, User,
};

async fn make_user(email: &str, is_admin: bool) -> User {
    create!(User {
        name: "Person",
        email: email.to_string(),
        password: "password-password",
        is_admin,
    })
    .await
    .expect("user")
}

async fn make_session() -> SubmissionSession {
    let session = create!(SubmissionSession {
        title: "Report Session",
        description: "",
        open_time: Time::new(0, 0, 0, 0).expect("open"),
        close_time: Time::new(23, 59, 0, 0).expect("close"),
        is_active: true,
    })
    .await
    .expect("session");
    create!(SessionColumn {
        session_id: session.id,
        column_type: "username",
        label: "Username",
        column_index: 0,
        is_required: true,
        order: 0,
    })
    .await
    .expect("column");
    create!(SessionPricingTier {
        session_id: session.id,
        min_count: 1,
        max_count: None,
        price_per_ok: "2.50".parse::<laravel::numeric::Decimal>().expect("decimal"),
    })
    .await
    .expect("tier");
    session
}

async fn make_submission(session: &SubmissionSession, user: &User, username: &str, rows: &[&str]) -> Submission {
    let today = laravel::now().date();
    let submission = create!(Submission {
        session_id: session.id,
        target_date: today,
        telegram_username: username.to_string(),
        user_id: Some(user.id as i64),
        id_count: rows.len() as i64,
        uploaded_file_name: "work.xlsx",
        submitted_at: laravel::now(),
    })
    .await
    .expect("submission");
    for row in rows {
        create!(SubmissionLine {
            submission_id: submission.id,
            username: row.to_string(),
            row_data: json!({ "Username": row }),
            is_duplicate: false,
        })
        .await
        .expect("line");
    }
    submission
}

fn app_with_telegram() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:fake-token")
        .create()
}

/// Telegram sendMessage payloads captured by the fake transport, so
/// the process-report tests can assert exactly what was "sent".
static REPORT_MESSAGES: Mutex<Vec<serde_json::Value>> = Mutex::new(Vec::new());

macro_rules! fake_telegram_capture {
    () => {
        client::fake().with("api.telegram.org/*", |request: &client::Request| {
            REPORT_MESSAGES
                .lock()
                .expect("capture lock")
                .push(request.data().clone());
            client::response().json(json!({ "ok": true, "result": { "message_id": 1 } }))
        })
    };
}

fn messages_to(chat_id: i64) -> Vec<serde_json::Value> {
    REPORT_MESSAGES
        .lock()
        .expect("capture lock")
        .iter()
        .filter(|message| message["chat_id"].as_i64() == Some(chat_id))
        .cloned()
        .collect()
}

#[laravel::test]
async fn session_tier_price_six_decimal_places_saves(app: Application) {
    // The price per OK follows the same money rule as coin tiers
    // (user order 2026-12-09): up to 6 decimal places, stored exactly.
    // Counts stay integral — they count discrete OKs.
    let admin = make_user("tier6-admin@telegram.local", true).await;

    app.post("/admin/sessions/new/")
        .acting_as(&admin)
        .form([
            ("title", "Precise Session"),
            ("description", ""),
            ("open_time", "09:00"),
            ("close_time", "17:00"),
            ("is_active", "true"),
            ("columns_json", "[]"),
            (
                "tiers_json",
                r#"[{"min_count":1,"max_count":null,"price_per_ok":"0.000001"}]"#,
            ),
        ])
        .await
        .assert_redirect_to("/admin/sessions/");

    let tiers = SessionPricingTier::query().get().await.expect("tiers");
    assert_eq!(tiers.len(), 1);
    assert_eq!(tiers[0].min_count, 1);
    assert_eq!(
        tiers[0].price_per_ok,
        "0.000001".parse::<laravel::numeric::Decimal>().expect("decimal")
    );
}

#[laravel::test]
async fn session_tier_price_seven_decimal_places_is_rejected(app: Application) {
    let admin = make_user("tier7-admin@telegram.local", true).await;

    app.post("/admin/sessions/new/")
        .acting_as(&admin)
        .form([
            ("title", "Too Precise Session"),
            ("description", ""),
            ("open_time", "09:00"),
            ("close_time", "17:00"),
            ("is_active", "true"),
            ("columns_json", "[]"),
            (
                "tiers_json",
                r#"[{"min_count":1,"max_count":null,"price_per_ok":"0.0000001"}]"#,
            ),
        ])
        .await
        .assert_redirect_to("/admin/sessions/new/");
    assert_eq!(SubmissionSession::query().count().await.expect("count"), 0);
    assert_eq!(SessionPricingTier::query().count().await.expect("count"), 0);
}

#[laravel::test]
async fn session_toggle_flips_active(app: Application) {
    let admin = make_user("tog-admin@telegram.local", true).await;
    let session = make_session().await;
    app.post(format!("/admin/sessions/{}/toggle/", session.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/sessions/");
    let after = SubmissionSession::find(session.id).await.expect("q").expect("session");
    assert!(!after.is_active);
}

#[laravel::test]
async fn download_workbook_for_date(app: Application) {
    let admin = make_user("dl-admin@telegram.local", true).await;
    let user = make_user("dl-user@telegram.local", false).await;
    let session = make_session().await;
    make_submission(&session, &user, "@worker", &["alice", "bob"]).await;

    let today = laravel::now().date();
    let response = app
        .get(format!("/admin/sessions/{}/download/?date={today}", session.id))
        .acting_as(&admin)
        .await;
    response.assert_ok();
    assert!(
        response
            .header("content-type")
            .unwrap_or_default()
            .contains("spreadsheetml"),
        "download must be an xlsx"
    );
}

#[laravel::test]
async fn process_report_marks_ok_and_prices(app: Application) {
    let _http = client::fake();
    let admin = make_user("rep-admin@telegram.local", true).await;
    let user = make_user("rep-user@telegram.local", false).await;
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 777001,
        username: "worker",
    })
    .await
    .expect("profile");
    let session = make_session().await;
    let global = create!(GlobalPaymentMethod {
        name: "bKash",
        description: "",
        is_active: true,
    })
    .await
    .expect("global");
    let submission = make_submission(&session, &user, "@worker", &["alice", "bob", "carol"]).await;
    create!(SubmissionPayment {
        submission_id: submission.id,
        payment_method_id: global.id,
        payment_number: "01700000000",
        is_global: true,
    })
    .await
    .expect("payment");

    // OK list: alice + carol (bob not approved).
    let today = laravel::now().date();
    let response = app
        .post(format!("/admin/sessions/{}/report/", session.id))
        .acting_as(&admin)
        .attach(
            "ok_file",
            laravel::http::client::Attachment::from_data("alice\ncarol\n".as_bytes().to_vec(), "ok.txt")
                .mime("text/plain"),
        )
        .form([("target_date", &today.to_string())])
        .await;
    response.assert_ok();
    assert!(
        response
            .header("content-type")
            .unwrap_or_default()
            .contains("spreadsheetml"),
        "report response must be the workbook"
    );

    let after = Submission::find(submission.id).await.expect("q").expect("submission");
    assert_eq!(after.ok_count, 2);
    let ok_lines = SubmissionLine::query()
        .filter(SubmissionLine::submission_id.eq(submission.id))
        .filter(SubmissionLine::is_ok.eq(true))
        .count()
        .await
        .expect("count");
    assert_eq!(ok_lines, 2);

    // Reprocessing with an empty list resets the marks (source behaviour).
    app.post(format!("/admin/sessions/{}/report/", session.id))
        .acting_as(&admin)
        .attach(
            "ok_file",
            laravel::http::client::Attachment::from_data("nobody\n".as_bytes().to_vec(), "ok.txt").mime("text/plain"),
        )
        .form([("target_date", &today.to_string())])
        .await
        .assert_ok();
    let reset = Submission::find(submission.id).await.expect("q").expect("submission");
    assert_eq!(reset.ok_count, 0);
}

#[laravel::test(app = app_with_telegram)]
async fn process_report_sends_payment_dm_and_flashes_count(app: Application) {
    let _http = fake_telegram_capture!();
    let admin = make_user("dm-admin@telegram.local", true).await;
    let user = make_user("dm-user@telegram.local", false).await;
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 777101,
        username: "worker",
    })
    .await
    .expect("profile");
    let session = make_session().await;
    let global = create!(GlobalPaymentMethod {
        name: "bKash",
        description: "",
        is_active: true,
    })
    .await
    .expect("global");
    let submission = make_submission(&session, &user, "@worker", &["alice", "bob", "carol"]).await;
    create!(SubmissionPayment {
        submission_id: submission.id,
        payment_method_id: global.id,
        payment_number: "01700000000",
        is_global: true,
    })
    .await
    .expect("payment");

    let today = laravel::now().date();
    let response = app
        .post(format!("/admin/sessions/{}/report/", session.id))
        .acting_as(&admin)
        .attach(
            "ok_file",
            laravel::http::client::Attachment::from_data("alice\ncarol\n".as_bytes().to_vec(), "ok.txt")
                .mime("text/plain"),
        )
        .form([("target_date", &today.to_string())])
        .await;
    response.assert_ok();
    response.assert_download(&format!("Report Session_{today}_payment_report.xlsx"));

    // The earner receives the source's payment-report DM, byte for
    // byte: Markdown, web-page preview disabled, amounts at `:.2f`.
    let sent = messages_to(777101);
    assert_eq!(sent.len(), 1, "exactly one payment report DM: {sent:?}");
    let message = &sent[0];
    assert_eq!(message["parse_mode"], json!("Markdown"));
    assert_eq!(message["disable_web_page_preview"], json!(true));
    let expected = format!(
        "📊 *Payment Report*\n━━━━━━━━━━━━━━━━━━━━\n📋 *Session:* Report Session\n📅 *Date:* {today}\n\n✅ *Approved IDs:* 2\n💵 *Rate:* ৳2.50 per ID\n💰 *Total Payment:* ৳5.00\n\n💳 *Payment Methods:*\n  bKash: `01700000000`\n━━━━━━━━━━━━━━━━━━━━\n_Thank you for your work! 🎉_"
    );
    assert_eq!(message["text"], json!(expected));

    // The source flashes "Payment reports sent to N user(s) via
    // Telegram." — it survives the download response and surfaces on
    // the next admin page, like Django messages.
    app.get("/admin/sessions/")
        .acting_as(&admin)
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .flash("status", "Payment reports sent to 1 user(s) via Telegram.");
}

#[laravel::test(app = app_with_telegram)]
async fn process_report_without_oks_sends_nothing_and_flashes_nothing(app: Application) {
    let _http = fake_telegram_capture!();
    let admin = make_user("nodm-admin@telegram.local", true).await;
    let user = make_user("nodm-user@telegram.local", false).await;
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 777102,
        username: "worker2",
    })
    .await
    .expect("profile");
    let session = make_session().await;
    make_submission(&session, &user, "@worker2", &["alice"]).await;

    let today = laravel::now().date();
    let response = app
        .post(format!("/admin/sessions/{}/report/", session.id))
        .acting_as(&admin)
        .attach(
            "ok_file",
            laravel::http::client::Attachment::from_data("nobody\n".as_bytes().to_vec(), "ok.txt").mime("text/plain"),
        )
        .form([("target_date", &today.to_string())])
        .await;
    response.assert_ok();

    // No earner has OKs: the source sends no DM and sets no flash.
    assert!(messages_to(777102).is_empty());
    app.get("/admin/sessions/")
        .acting_as(&admin)
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .missing_flash("status");
}

#[laravel::test(app = app_with_telegram)]
async fn process_report_dm_names_deactivated_payment_methods(app: Application) {
    // The source builds the DM's payment lines from every payment,
    // even when the method has since been deactivated (only the
    // workbook's columns are limited to active methods).
    let _http = fake_telegram_capture!();
    let admin = make_user("oldm-admin@telegram.local", true).await;
    let user = make_user("oldm-user@telegram.local", false).await;
    create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 777103,
        username: "worker3",
    })
    .await
    .expect("profile");
    let session = make_session().await;
    let global = create!(GlobalPaymentMethod {
        name: "Nagad",
        description: "",
        is_active: false,
    })
    .await
    .expect("global");
    let submission = make_submission(&session, &user, "@worker3", &["alice"]).await;
    create!(SubmissionPayment {
        submission_id: submission.id,
        payment_method_id: global.id,
        payment_number: "01800000000",
        is_global: true,
    })
    .await
    .expect("payment");

    let today = laravel::now().date();
    app.post(format!("/admin/sessions/{}/report/", session.id))
        .acting_as(&admin)
        .attach(
            "ok_file",
            laravel::http::client::Attachment::from_data("alice\n".as_bytes().to_vec(), "ok.txt").mime("text/plain"),
        )
        .form([("target_date", &today.to_string())])
        .await
        .assert_ok();

    let sent = messages_to(777103);
    assert_eq!(sent.len(), 1, "exactly one payment report DM: {sent:?}");
    let text = sent[0]["text"].as_str().expect("DM text");
    assert!(
        text.contains("  Nagad: `01800000000`"),
        "DM must name the deactivated method: {text}"
    );
}

#[laravel::test]
async fn delete_except_last_keeps_newest(app: Application) {
    let admin = make_user("del-admin@telegram.local", true).await;
    let user = make_user("del-user@telegram.local", false).await;
    let session = make_session().await;
    for name in ["one", "two", "three"] {
        make_submission(&session, &user, &format!("@{name}"), &["x"]).await;
    }
    app.post("/admin/submissions/delete-except-last/")
        .acting_as(&admin)
        .form([("keep_last", "1"), ("session_id", "")])
        .await
        .assert_redirect_to("/admin/submissions/");
    assert_eq!(Submission::query().count().await.expect("count"), 1);
    assert_eq!(SubmissionLine::query().count().await.expect("count"), 1);
}

#[laravel::test]
async fn ban_and_suspend_actions(app: Application) {
    let admin = make_user("ban-admin@telegram.local", true).await;
    let user = make_user("ban-user@telegram.local", false).await;
    let profile = create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 606060,
        username: "target",
    })
    .await
    .expect("profile");

    app.post("/admin/users/action/")
        .acting_as(&admin)
        .json(json!({ "action": "suspend_6h", "profile_ids": [profile.id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true, "updated": 1 }));
    let after = TelegramProfile::find(profile.id).await.expect("q").expect("profile");
    assert!(after.is_banned);
    assert_eq!(after.ban_reason, "Temporary suspension");
    assert!(after.banned_until.is_some());

    app.post("/admin/users/action/")
        .acting_as(&admin)
        .json(json!({ "action": "unban", "profile_ids": [profile.id] }))
        .await
        .assert_ok();
    let mut after = TelegramProfile::find(profile.id).await.expect("q").expect("profile");
    assert!(!after.is_banned);
    assert!(after.banned_until.is_none());
    let _ = update!(after {
        username: "target".to_string()
    })
    .await;
}

#[laravel::test]
async fn configs_singletons_and_report_marks(app: Application) {
    let admin = make_user("cfg-admin@telegram.local", true).await;
    let session = make_session().await;

    app.post("/admin/configs/start-message/")
        .acting_as(&admin)
        .form([("message_text", "Hello admins"), ("button_text", "Open")])
        .await
        .assert_redirect_to("/admin/configs/bot/");
    let report_date = "2026-12-08".to_string();
    let report_file = "ok.txt".to_string();
    let report_total = "42".to_string();
    app.post("/admin/configs/reports/")
        .acting_as(&admin)
        .form([
            ("session_id", &session.id.to_string()),
            ("target_date", &report_date),
            ("ok_list_file_name", &report_file),
            ("total_ok_usernames", &report_total),
        ])
        .await
        .assert_redirect_to("/admin/configs/reports/");
    let report = ProcessedReport::query().first().await.expect("q").expect("report");
    assert_eq!(report.total_ok_usernames, 42);

    // Configs landing redirects to the first group page (workstream I).
    app.get("/admin/configs/")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/configs/bot/");
    app.get("/admin/configs/bot/").acting_as(&admin).await.assert_ok();
    app.get("/admin/sessions/").acting_as(&admin).await.assert_ok();
    app.get("/admin/submissions/").acting_as(&admin).await.assert_ok();
    app.get("/admin/users/").acting_as(&admin).await.assert_ok();
}

// ── Audit wave 2: report safety, caps, and search ────────────────────

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Minimal stored (uncompressed) ZIP archive.
fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let crc = crc32(data);
        let offset = out.len() as u32;
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // stored
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // stored
        central.extend_from_slice(&0u16.to_le_bytes()); // time
        central.extend_from_slice(&0u16.to_le_bytes()); // date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0u8; 12]); // extra/comment/disk/attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// An .xlsx whose workbook declares no sheets: it opens as a ZIP but
/// its sheet range cannot be read.
fn sheetless_xlsx() -> Vec<u8> {
    zip_bytes(&[
        (
            "[Content_Types].xml",
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
        ),
        (
            "xl/workbook.xml",
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheets></sheets></workbook>"#,
        ),
    ])
}

#[laravel::test]
async fn unreadable_ok_list_aborts_before_any_remark(app: Application) {
    // Audit B-H7: an OK-list .xlsx whose sheet cannot be range-read
    // must abort with an error BEFORE the reset phase — the existing
    // marks and counts stay exactly as they were.
    let _http = client::fake();
    let admin = make_user("b7-admin@telegram.local", true).await;
    let user = make_user("b7-user@telegram.local", false).await;
    let session = make_session().await;
    let submission = make_submission(&session, &user, "@worker", &["alice", "bob"]).await;
    let today = laravel::now().date();

    // Mark alice OK first (the state the corrupt run must preserve).
    app.post(format!("/admin/sessions/{}/report/", session.id))
        .acting_as(&admin)
        .attach(
            "ok_file",
            laravel::http::client::Attachment::from_data("alice\n".as_bytes().to_vec(), "ok.txt").mime("text/plain"),
        )
        .form([("target_date", &today.to_string())])
        .await
        .assert_ok();
    let marked = Submission::find(submission.id).await.expect("q").expect("submission");
    assert_eq!(marked.ok_count, 1);

    app.post(format!("/admin/sessions/{}/report/", session.id))
        .acting_as(&admin)
        .attach(
            "ok_file",
            laravel::http::client::Attachment::from_data(sheetless_xlsx(), "ok.xlsx")
                .mime("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        )
        .form([("target_date", &today.to_string())])
        .await
        .assert_redirect_to(&format!("/admin/sessions/{}/report/", session.id));

    let after = Submission::find(submission.id).await.expect("q").expect("submission");
    assert_eq!(after.ok_count, 1, "corrupt OK list must not reset ok_count");
    let ok_lines = SubmissionLine::query()
        .filter(SubmissionLine::submission_id.eq(submission.id))
        .filter(SubmissionLine::is_ok.eq(true))
        .count()
        .await
        .expect("count");
    assert_eq!(ok_lines, 1, "corrupt OK list must not clear is_ok marks");
}

#[laravel::test]
async fn oversized_report_upload_is_rejected_before_parsing(app: Application) {
    // Audit S-F4: the report upload carries the same 10 MB cap as
    // the submission path.
    let _http = client::fake();
    let admin = make_user("cap-admin@telegram.local", true).await;
    let user = make_user("cap-user@telegram.local", false).await;
    let session = make_session().await;
    let submission = make_submission(&session, &user, "@worker", &["alice"]).await;
    let today = laravel::now().date();

    app.post(format!("/admin/sessions/{}/report/", session.id))
        .acting_as(&admin)
        .attach(
            "ok_file",
            laravel::http::client::Attachment::from_data(vec![0u8; 10 * 1024 * 1024 + 1], "ok.xlsx")
                .mime("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        )
        .form([("target_date", &today.to_string())])
        .await
        .assert_redirect_to(&format!("/admin/sessions/{}/report/", session.id));

    let after = Submission::find(submission.id).await.expect("q").expect("submission");
    assert_eq!(after.ok_count, 0);
}

#[laravel::test]
async fn malformed_session_json_payloads_keep_existing_children(app: Application) {
    // Audit B-M12: malformed columns_json / tiers_json on a session
    // update is a validation error that changes NOTHING.
    let admin = make_user("b12s-admin@telegram.local", true).await;
    let session = make_session().await;
    let edit = format!("/admin/sessions/{}/edit/", session.id);

    for (columns_json, tiers_json) in [
        (
            "not-json",
            r#"[{"min_count":1,"max_count":null,"price_per_ok":"2.50"}]"#,
        ),
        (
            r#"[{"column_type":"username","label":"Username","column_index":0,"is_required":true,"order":0}]"#,
            "{broken",
        ),
    ] {
        app.post(&edit)
            .acting_as(&admin)
            .form([
                ("title", "Report Session"),
                ("description", ""),
                ("open_time", "00:00"),
                ("close_time", "23:59"),
                ("is_active", "true"),
                ("columns_json", columns_json),
                ("tiers_json", tiers_json),
            ])
            .await
            .assert_redirect_to(&edit);
        assert_eq!(SessionColumn::query().count().await.expect("count"), 1, "columns wiped");
        assert_eq!(
            SessionPricingTier::query().count().await.expect("count"),
            1,
            "tiers wiped"
        );
    }
}

#[laravel::test]
async fn submissions_search_finds_matches_older_than_the_cap(app: Application) {
    // Audit P-M4: the ?q= filter applies before the 200-row cap, so a
    // match older than 200 newer submissions is still found.
    let admin = make_user("p4-admin@telegram.local", true).await;
    let user = make_user("p4-user@telegram.local", false).await;
    let session = make_session().await;
    make_submission(&session, &user, "@oldtimer", &[]).await;
    for i in 0..205 {
        make_submission(&session, &user, &format!("@new{i}"), &[]).await;
    }

    app.get("/admin/submissions/?q=oldtimer")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("Admin/Submissions")
        .has_count("submissions", 1)
        .equals("submissions.0.username", "@oldtimer");
}

#[laravel::test]
async fn report_marks_numeric_username_from_numeric_ok_cell(app: Application) {
    // Audit B-M8, report half: the OK list's numeric cell 12345 is
    // read as "12345" and matches the stored numeric username.
    let _http = client::fake();
    let admin = make_user("b8-admin@telegram.local", true).await;
    let user = make_user("b8-user@telegram.local", false).await;
    let session = make_session().await;
    let submission = make_submission(&session, &user, "@worker", &["12345", "alice"]).await;
    let today = laravel::now().date();

    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.write_number(0, 0, 12345.0).expect("write number");
    let bytes = workbook.save_to_buffer().expect("xlsx bytes");

    app.post(format!("/admin/sessions/{}/report/", session.id))
        .acting_as(&admin)
        .attach(
            "ok_file",
            laravel::http::client::Attachment::from_data(bytes, "ok.xlsx")
                .mime("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        )
        .form([("target_date", &today.to_string())])
        .await
        .assert_ok();

    let after = Submission::find(submission.id).await.expect("q").expect("submission");
    assert_eq!(after.ok_count, 1);
    let ok_lines = SubmissionLine::query()
        .filter(SubmissionLine::submission_id.eq(submission.id))
        .filter(SubmissionLine::is_ok.eq(true))
        .get()
        .await
        .expect("lines");
    assert_eq!(ok_lines.len(), 1);
    assert_eq!(ok_lines[0].username, "12345");
}
