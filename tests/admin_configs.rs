//! Workstream I: the Configs section is split into focused group pages.
//! Each group page renders ONLY its own settings (props-level proof).

use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{GlobalPaymentMethod, User, WorkMethod};

async fn make_admin() -> User {
    create!(User {
        name: "Cfg Admin",
        email: "groups-admin@telegram.local",
        password: "password-password",
        is_admin: true,
    })
    .await
    .expect("admin")
}

#[laravel::test]
async fn configs_landing_redirects_to_first_group(app: Application) {
    let admin = make_admin().await;
    app.get("/admin/configs/")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/configs/bot/");
}

#[laravel::test]
async fn each_group_page_renders_only_its_own_forms(app: Application) {
    let admin = make_admin().await;

    app.get("/admin/configs/bot/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Configs")
        .equals("group", "bot")
        .has("start_message")
        .missing("required_config")
        .missing("about_config")
        .missing("home_buttons")
        .missing("apk_links")
        .missing("work_methods");

    app.get("/admin/configs/gate/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Configs")
        .equals("group", "gate")
        .has("required_config")
        .missing("start_message")
        .missing("apk_links");
    // Note: `social_links` is a globally shared Inertia prop (public
    // footer data), so it is present on every page by design and is not
    // part of the group-isolation assertions.

    app.get("/admin/configs/about/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Configs")
        .equals("group", "about")
        .has("about_config")
        .has("home_buttons")
        .missing("start_message")
        .missing("global_methods");

    app.get("/admin/configs/links/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Configs")
        .equals("group", "links")
        .has("apk_links")
        .has("channel_links")
        .has("social_links")
        .missing("work_methods")
        .missing("required_config");

    app.get("/admin/configs/methods/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Configs")
        .equals("group", "methods")
        .has("work_methods")
        .missing("global_methods")
        .missing("apk_links")
        .missing("about_config");

    app.get("/admin/configs/payments/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Configs")
        .equals("group", "payments")
        .has("global_methods")
        .missing("work_methods")
        .missing("apk_links")
        .missing("about_config");

    app.get("/admin/configs/reports/")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Configs")
        .equals("group", "reports")
        .has("reports")
        .has("sessions")
        .missing("start_message");
}

/// Work/payment methods are separate groups now (user order
/// 2026-12-09): each save/delete returns to its own group page.
#[laravel::test]
async fn method_saves_return_to_their_own_group(app: Application) {
    let admin = make_admin().await;

    app.post("/admin/configs/work-methods/")
        .acting_as(&admin)
        .form([("f1", "How to work"), ("f2", "https://youtu.be/x"), ("f3", "")])
        .await
        .assert_redirect_to("/admin/configs/methods/");
    let work = WorkMethod::query().first().await.expect("q").expect("work method");
    app.post(format!("/admin/configs/work-methods/{}/delete/", work.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/configs/methods/");

    app.post("/admin/configs/global-methods/")
        .acting_as(&admin)
        .form([("f1", "bKash"), ("f2", "Personal number")])
        .await
        .assert_redirect_to("/admin/configs/payments/");
    let global = GlobalPaymentMethod::query()
        .first()
        .await
        .expect("q")
        .expect("global method");
    app.post(format!("/admin/configs/global-methods/{}/delete/", global.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/configs/payments/");
}
