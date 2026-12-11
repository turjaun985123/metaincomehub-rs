use laravel::db::Transaction;

/// Decision D1 (user-approved 2026-12-11): order submit responds
/// first and the Telegram group send runs in a background task
/// holding the screenshot bytes in memory. `group_send_state` is the
/// visible marker for that send — 'sending' is persisted before the
/// response, then resolved to 'sent' (file_id stored) or 'failed'
/// (group_send_error recorded). A row stuck on 'sending' means the
/// process died mid-send and the screenshot never reached the group;
/// it is deliberately never auto-cleared, so the loss stays visible
/// in the admin panel. `group_send_started_at` says since when.
/// Empty state = legacy row from the inline-send era (display state
/// is derived from file_id / group_send_error) or no screenshot.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |t| {
            t.string("group_send_state").length(20).default("");
            t.timestamp("group_send_started_at").nullable();
        })
        .await?;
    Ok(())
}
