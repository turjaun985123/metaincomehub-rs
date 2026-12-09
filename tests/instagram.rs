use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil::Time;

use app::models::{
    GlobalPaymentMethod, SessionColumn, Submission, SubmissionLine, SubmissionPayment, SubmissionSession,
    TelegramProfile, User, UserPaymentMethod,
};

fn xlsx_bytes(rows: &[&[&str]]) -> Vec<u8> {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    for (r, row) in rows.iter().enumerate() {
        for (c, value) in row.iter().enumerate() {
            sheet.write_string(r as u32, c as u16, *value).expect("write cell");
        }
    }
    workbook.save_to_buffer().expect("xlsx bytes")
}

async fn make_user(email: &str) -> (User, TelegramProfile) {
    let user = create!(User {
        name: "Worker",
        email: email.to_string(),
        password: "password-password",
    })
    .await
    .expect("user");
    let profile = create!(TelegramProfile {
        user_id: user.id as i64,
        telegram_id: 31337,
        username: "worker",
    })
    .await
    .expect("profile");
    (user, profile)
}

async fn make_session(is_active: bool) -> SubmissionSession {
    let session = create!(SubmissionSession {
        title: "Daily IDs",
        description: "",
        open_time: Time::new(0, 0, 0, 0).expect("open"),
        close_time: Time::new(23, 59, 0, 0).expect("close"),
        is_active,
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
    .expect("col1");
    create!(SessionColumn {
        session_id: session.id,
        column_type: "text",
        label: "Link",
        column_index: 1,
        is_required: true,
        order: 1,
    })
    .await
    .expect("col2");
    session
}

#[laravel::test]
async fn home_lists_only_open_sessions(app: Application) {
    let (user, _) = make_user("ig-home@telegram.local").await;
    make_session(true).await;
    make_session(false).await;
    app.get("/instagram-work/")
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok();
}

#[laravel::test]
async fn closed_session_shows_closed_page(app: Application) {
    let (user, _) = make_user("ig-closed@telegram.local").await;
    let session = make_session(false).await;
    app.get(format!("/instagram-work/submit/{}/", session.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok();
    let count = Submission::query().count().await.expect("count");
    assert_eq!(count, 0);
}

#[laravel::test]
async fn submit_dedups_and_links_payments(app: Application) {
    let (user, _) = make_user("ig-submit@telegram.local").await;
    let session = make_session(true).await;

    let global = create!(GlobalPaymentMethod {
        name: "bKash",
        description: "",
        is_active: true,
    })
    .await
    .expect("global");
    let saved = create!(UserPaymentMethod {
        user_id: user.id as i64,
        global_method_id: global.id,
        account_number: "01700000000",
        is_active: true,
    })
    .await
    .expect("saved");

    // alice + bob are new; ALICE duplicates alice within the same file.
    let bytes = xlsx_bytes(&[&["alice", "l1"], &["bob", "l2"], &["ALICE", "l3"]]);
    app.post(format!("/instagram-work/submit/{}/", session.id))
        .acting_as(&user)
        .with_ip([203, 0, 113, 7])
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .attach(
            "excel_file",
            Attachment::from_data(bytes, "work.xlsx")
                .mime("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        )
        .form([("id_count", "3"), ("saved_method_ids", &format!("[{}]", saved.id))])
        .await
        .assert_ok();

    let submission = Submission::query().first().await.expect("query").expect("submission");
    assert_eq!(submission.id_count, 2);
    assert_eq!(submission.telegram_username, "@worker");
    assert_eq!(submission.uploaded_file_name, "work.xlsx");
    // The source stores REMOTE_ADDR on the submission; so does the port.
    assert_eq!(submission.ip_address.as_deref(), Some("203.0.113.7"));

    let lines = SubmissionLine::query()
        .filter(SubmissionLine::submission_id.eq(submission.id))
        .get()
        .await
        .expect("lines");
    assert_eq!(lines.len(), 2);

    let payments = SubmissionPayment::query()
        .filter(SubmissionPayment::submission_id.eq(submission.id))
        .get()
        .await
        .expect("payments");
    assert_eq!(payments.len(), 1);
    assert_eq!(payments[0].payment_method_id, global.id);
    assert_eq!(payments[0].payment_number, "01700000000");

    // The used-methods endpoint now reports the global method as used.
    app.get(format!("/instagram-work/submit/{}/used-methods/", session.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .await
        .assert_ok()
        .assert_json(json!({ "used_method_ids": [global.id] }));

    // Resubmitting the same usernames: everything duplicates, and the
    // already-used payment method is not linked again.
    let bytes = xlsx_bytes(&[&["alice", "l1"], &["bob", "l2"]]);
    app.post(format!("/instagram-work/submit/{}/", session.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .attach(
            "excel_file",
            Attachment::from_data(bytes, "work2.xlsx")
                .mime("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        )
        .form([("id_count", "2"), ("saved_method_ids", &format!("[{}]", saved.id))])
        .await
        .assert_ok();

    let submissions = Submission::query()
        .order_by(Submission::id.asc())
        .get()
        .await
        .expect("submissions");
    assert_eq!(submissions.len(), 2);
    assert_eq!(submissions[1].id_count, 0);
    assert_eq!(submissions[1].ip_address.as_deref(), Some("127.0.0.1"));
    let second_payments = SubmissionPayment::query()
        .filter(SubmissionPayment::submission_id.eq(submissions[1].id))
        .count()
        .await
        .expect("count");
    assert_eq!(second_payments, 0);
}

#[laravel::test]
async fn row_errors_block_the_submission(app: Application) {
    let (user, _) = make_user("ig-errors@telegram.local").await;
    let session = make_session(true).await;

    // Second row misses the required Link column value.
    let bytes = xlsx_bytes(&[&["alice", "l1"], &["bob", ""]]);
    app.post(format!("/instagram-work/submit/{}/", session.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .attach(
            "excel_file",
            Attachment::from_data(bytes, "work.xlsx")
                .mime("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        )
        .form([("id_count", "2"), ("saved_method_ids", "[]")])
        .await
        .assert_ok();

    assert_eq!(Submission::query().count().await.expect("count"), 0);
}

#[laravel::test]
async fn non_excel_upload_is_rejected(app: Application) {
    let (user, _) = make_user("ig-badfile@telegram.local").await;
    let session = make_session(true).await;

    app.post(format!("/instagram-work/submit/{}/", session.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .attach("excel_file", Attachment::fake("notes.txt", 64))
        .form([("id_count", "1"), ("saved_method_ids", "[]")])
        .await
        .assert_ok();

    assert_eq!(Submission::query().count().await.expect("count"), 0);
}

fn xlsx_bytes_numeric_first_col(rows: &[(f64, &str)]) -> Vec<u8> {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    for (r, (number, link)) in rows.iter().enumerate() {
        sheet.write_number(r as u32, 0, *number).expect("write number");
        sheet.write_string(r as u32, 1, *link).expect("write link");
    }
    workbook.save_to_buffer().expect("xlsx bytes")
}

#[laravel::test]
async fn numeric_username_is_stored_without_decimal_suffix(app: Application) {
    // Audit B-M8: a numeric username cell must be stored as "12345",
    // exactly how the report matcher reads OK lists — "12345.0"
    // could never be marked OK and never paid.
    let (user, _) = make_user("ig-numeric@telegram.local").await;
    let session = make_session(true).await;

    let bytes = xlsx_bytes_numeric_first_col(&[(12345.0, "l1")]);
    app.post(format!("/instagram-work/submit/{}/", session.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .attach(
            "excel_file",
            Attachment::from_data(bytes, "work.xlsx")
                .mime("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        )
        .form([("id_count", "1"), ("saved_method_ids", "[]")])
        .await
        .assert_ok();

    let lines = SubmissionLine::query().get().await.expect("lines");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].username, "12345");
}

#[laravel::test]
async fn workbook_over_the_row_cap_is_rejected(app: Application) {
    // Audit S-F4/B-M16: more than 10,000 parsed rows is a form error
    // and nothing is stored, however small the file is.
    let (user, _) = make_user("ig-rowcap@telegram.local").await;
    let session = make_session(true).await;

    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    for r in 0..10_001u32 {
        sheet.write_string(r, 0, format!("user{r}")).expect("write user");
        sheet.write_string(r, 1, "link").expect("write link");
    }
    let bytes = workbook.save_to_buffer().expect("xlsx bytes");

    app.post(format!("/instagram-work/submit/{}/", session.id))
        .acting_as(&user)
        .with_session(serde_json::json!({ "tg_web_token": "gate-token" }))
        .cookie("tg_web_check", "gate-token")
        .attach(
            "excel_file",
            Attachment::from_data(bytes, "work.xlsx")
                .mime("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        )
        .form([("id_count", "10001"), ("saved_method_ids", "[]")])
        .await
        .assert_ok()
        .assert_inertia()
        .component("Instagram/Submit")
        .equals(
            "errors.0",
            "This workbook has too many rows (10001). At most 10000 rows can be submitted at once.",
        );

    assert_eq!(Submission::query().count().await.expect("count"), 0);
    assert_eq!(SubmissionLine::query().count().await.expect("count"), 0);
}
