use laravel::db::AnyTransaction;

/// Live-only feature (post-zip update, user screenshot 2026-12-08):
/// Telegram broadcast with bot `/admin` login. Tables persist per-user
/// deliveries so a broadcast resumes after restarts and never restarts
/// from zero; `bot_blocked` marks profiles that blocked the bot (403).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("broadcasts", |t| {
            t.id();
            t.foreign_id("sender_user_id").nullable().references("users").null_on_delete();
            t.big_integer("sender_telegram_id").default(0);
            t.text("text");
            t.string("status").length(20).default("draft").index();
            t.big_integer("total_count").default(0);
            t.big_integer("sent_count").default(0);
            t.big_integer("failed_count").default(0);
            t.big_integer("blocked_count").default(0);
            t.timestamp("started_at").nullable();
            t.timestamp("finished_at").nullable();
            t.timestamps();
        })
        .await?;
    tx.schema()
        .create("broadcast_deliveries", |t| {
            t.id();
            t.foreign_id("broadcast_id").constrained().cascade_on_delete();
            t.foreign_id("telegram_profile_id").constrained().cascade_on_delete();
            t.big_integer("chat_id");
            t.string("status").length(20).default("queued").index();
            t.big_integer("attempts").default(0);
            t.text("error").default("");
            t.timestamp("sent_at").nullable();
            t.timestamps();
            t.index(["broadcast_id", "status"]);
        })
        .await?;
    tx.schema()
        .create("bot_admin_sessions", |t| {
            t.id();
            t.big_integer("telegram_id").unique();
            t.foreign_id("user_id").constrained().cascade_on_delete();
            t.timestamp("expires_at");
            t.timestamps();
        })
        .await?;
    tx.schema()
        .alter("telegram_profiles", |t| {
            t.boolean("bot_blocked").default(false);
        })
        .await?;
    Ok(())
}
