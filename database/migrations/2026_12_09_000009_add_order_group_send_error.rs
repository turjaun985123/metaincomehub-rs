use laravel::db::AnyTransaction;

/// Workstream K (user's main rule, 2026-12-09): Telegram failures must
/// never be silent. When an order's group send fails, the Telegram
/// error description is recorded here so the failure is visible in the
/// admin panel instead of vanishing. Empty = no recorded failure.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |t| {
            t.text("group_send_error").nullable();
        })
        .await?;
    Ok(())
}
