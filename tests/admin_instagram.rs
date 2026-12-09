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
