use laravel::db::Transaction;

/// Audit 2026-12-09 (P-H1/P-H2/P-H3/P-H5/P-L2 + B-H4): the admin lists
/// and the Instagram dedup/report paths filter by `user_id` and by
/// (session_id, target_date) on tables that had no index on those
/// columns, so every lookup was a full scan. Add the missing indexes,
/// index submission_rows by submission, and make
/// `orders.screenshot_hash` UNIQUE — the application already treats the
/// hash as a global dedup key (one screenshot, one order), so the
/// database now backstops the check-then-insert in the order flow.
/// The live database has no orders yet, so the unique index builds
/// cleanly; NULL hashes stay exempt (unique indexes admit many NULLs
/// on both PostgreSQL and SQLite), matching the current semantics
/// where orders without a screenshot never collide.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |t| {
            t.index("user_id");
        })
        .await?;
    tx.schema()
        .alter("submissions", |t| {
            t.index("user_id");
            t.index(["session_id", "target_date"]);
        })
        .await?;
    tx.schema()
        .alter("telegram_profiles", |t| {
            t.index("user_id");
        })
        .await?;
    tx.schema()
        .alter("submission_rows", |t| {
            t.index("submission_id");
        })
        .await?;
    tx.schema()
        .alter("orders", |t| {
            t.drop_index(["screenshot_hash"]);
            t.unique("screenshot_hash");
        })
        .await?;
    Ok(())
}
