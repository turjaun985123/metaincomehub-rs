use laravel::db::AnyTransaction;

/// MetaIncomeHub domain tables, ported from the Django migrations
/// (home 0001, payments 0001-0003, coins 0001-0010, telegram_auth 0001-0004,
/// alllinks 0001-0007, instagram_work 0001-0006) preserving fields,
/// defaults, uniques and the performance indexes added upstream.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().create("home_buttons", |t| {
        t.id(); t.string("label").length(100); t.string("url").length(200);
        t.big_integer("order").default(0); t.boolean("is_active").default(true);
    }).await?;
    tx.schema().create("global_payment_methods", |t| {
        t.id(); t.string("name").length(100).unique(); t.string("description").length(255).default("");
        t.boolean("is_active").default(true); t.timestamps();
    }).await?;
    tx.schema().create("user_payment_methods", |t| {
        t.id(); t.foreign_id("user_id").constrained().cascade_on_delete();
        t.foreign_id("global_method_id").references("global_payment_methods").cascade_on_delete();
        t.string("account_number").length(100); t.boolean("is_active").default(true); t.timestamps();
        t.unique(["user_id", "global_method_id"]);
    }).await?;
    tx.schema().create("telegram_profiles", |t| {
        t.id(); t.foreign_id("user_id").constrained().cascade_on_delete();
        t.big_integer("telegram_id").unique();
        t.string("username").length(255).default(""); t.string("first_name").length(255).default("");
        t.string("last_name").length(255).default(""); t.string("language_code").length(10).default("");
        t.boolean("is_premium").default(false);
        t.boolean("is_banned").default(false).index(); t.text("ban_reason").default("");
        t.timestamp("banned_until").nullable(); t.timestamp("banned_at").nullable(); t.timestamps();
    }).await?;
    tx.schema().create("bot_start_messages", |t| {
        t.id(); t.text("message_text"); t.string("button_text").length(100).default("Open MetaIncomeHub"); t.timestamps();
    }).await?;
    tx.schema().create("coins", |t| {
        t.id(); t.string("name").length(200); t.text("description").default("");
        t.boolean("is_active").default(true); t.big_integer("order").default(0);
        t.boolean("require_sender_token").default(false);
        t.string("sender_token_label").length(100).default("Sender Username / Coupon Code");
        t.timestamps();
    }).await?;
    tx.schema().create("price_tiers", |t| {
        t.id(); t.foreign_id("coin_id").constrained().cascade_on_delete();
        t.big_integer("min_amount"); t.big_integer("max_amount"); t.decimal("price_per_k", 10, 2);
    }).await?;
    tx.schema().create("receiver_accounts", |t| {
        t.id(); t.foreign_id("coin_id").constrained().cascade_on_delete();
        t.string("username").length(200); t.string("note").length(300).default("");
    }).await?;
    tx.schema().create("orders", |t| {
        t.id(); t.string("order_id").length(20).unique();
        t.foreign_id("coin_id").constrained();
        t.string("telegram_username").length(200);
        t.foreign_id("user_id").nullable().constrained().null_on_delete();
        t.string("sender_token").length(200).default("");
        t.big_integer("coin_amount"); t.decimal("total_amount", 12, 2);
        t.string("screenshot_telegram_file_id").length(500).default("");
        t.string("screenshot_url").length(255).default("");
        t.string("screenshot_hash").length(64).nullable().index();
        t.string("status").length(20).default("pending").index();
        t.timestamps(); t.index(["coin_id", "status"]); t.index("created_at");
    }).await?;
    tx.schema().create("order_payments", |t| {
        t.id(); t.foreign_id("order_id").references("orders").cascade_on_delete();
        t.foreign_id("payment_method_id").references("global_payment_methods");
        t.string("user_number").length(100); t.decimal("amount", 12, 2); t.boolean("is_global").default(true);
    }).await?;
    tx.schema().create("submission_sessions", |t| {
        t.id(); t.string("title").length(255); t.text("description").default("");
        t.time("open_time"); t.time("close_time"); t.boolean("is_active").default(true); t.timestamps();
    }).await?;
    tx.schema().create("session_columns", |t| {
        t.id(); t.foreign_id("session_id").references("submission_sessions").cascade_on_delete();
        t.string("column_type").length(50); t.string("label").length(100);
        t.big_integer("column_index"); t.boolean("is_required").default(true); t.big_integer("order").default(0);
        t.unique(["session_id", "column_index"]);
    }).await?;
    tx.schema().create("session_pricing_tiers", |t| {
        t.id(); t.foreign_id("session_id").references("submission_sessions").cascade_on_delete();
        t.big_integer("min_count"); t.big_integer("max_count").nullable(); t.decimal("price_per_ok", 10, 2);
    }).await?;
    tx.schema().create("submissions", |t| {
        t.id(); t.foreign_id("session_id").references("submission_sessions").cascade_on_delete();
        t.date("target_date").index(); t.string("telegram_username").length(255);
        t.foreign_id("user_id").nullable().constrained().null_on_delete();
        t.big_integer("id_count").default(0); t.big_integer("ok_count").default(0);
        t.string("uploaded_file_name").length(255).default("");
        t.timestamp("submitted_at").use_current(); t.string("ip_address").length(45).nullable();
    }).await?;
    tx.schema().create("submission_payments", |t| {
        t.id(); t.foreign_id("submission_id").constrained().cascade_on_delete();
        t.foreign_id("payment_method_id").references("global_payment_methods").cascade_on_delete();
        t.string("payment_number").length(255); t.boolean("is_global").default(true);
        t.unique(["submission_id", "payment_method_id"]);
    }).await?;
    tx.schema().create("submission_rows", |t| {
        t.id(); t.foreign_id("submission_id").constrained().cascade_on_delete();
        t.string("username").length(255); t.jsonb("row_data");
        t.boolean("is_duplicate").default(false); t.boolean("is_ok").default(false).index();
    }).await?;
    tx.schema().create("processed_reports", |t| {
        t.id(); t.foreign_id("session_id").references("submission_sessions").cascade_on_delete();
        t.date("target_date"); t.string("ok_list_file_name").length(255);
        t.big_integer("total_ok_usernames").default(0); t.timestamps();
    }).await?;
    tx.schema().create("apk_links", |t| {
        t.id(); t.string("app_name").length(200); t.string("apk_link").length(500); t.timestamps();
    }).await?;
    tx.schema().create("work_methods", |t| {
        t.id(); t.string("title").length(300); t.string("video_link").length(500);
        t.string("thumbnail_telegram_file_id").length(500).default(""); t.timestamps();
    }).await?;
    tx.schema().create("channel_links", |t| {
        t.id(); t.string("channel_name").length(200); t.string("link").length(500);
        t.string("icon_class").length(100).default("fab fa-telegram"); t.timestamps();
    }).await?;
    tx.schema().create("social_links", |t| {
        t.id(); t.string("platform").length(100); t.string("url").length(500);
        t.string("icon_class").length(100).default("fas fa-link");
        t.big_integer("order").default(0); t.boolean("is_active").default(true);
    }).await?;
    tx.schema().create("telegram_required_configs", |t| {
        t.id(); t.string("bot_link").length(500).default("https://t.me/");
    }).await?;
    tx.schema().create("about_us_configs", |t| {
        t.id(); t.string("title").length(200).default("About Us"); t.text("content").default("");
        t.string("icon_class").length(100).default("fas fa-users");
    }).await
}
