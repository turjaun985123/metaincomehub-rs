use laravel::db::Transaction;

/// Audit 2026-12-09 (B-M13): Telegram delivers webhook updates
/// at-least-once, but nothing recorded which `update_id`s had already
/// run, so a redelivery re-executed side effects (duplicate /start
/// replies, re-applied order callbacks, double broadcast confirms).
/// This table is the dedup store: the webhook claims an update_id
/// before processing and stamps `completed_at` after success; a
/// redelivery of a completed update is acknowledged without running
/// anything. Rows are pruned after a week by the claim path.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("processed_telegram_updates", |t| {
            t.id();
            t.big_integer("update_id").unique();
            t.timestamp("completed_at").nullable();
            t.timestamps();
            t.index("created_at");
        })
        .await?;
    Ok(())
}
