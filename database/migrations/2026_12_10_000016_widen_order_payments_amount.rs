use laravel::db::Transaction;

/// Audit 2026-12-09 (B-M7): migration 000010 widened order totals and
/// tier prices to 6 decimal places but missed `order_payments.amount`,
/// which stayed decimal(12,2) — per-payment amounts were silently
/// rounded to 2dp on PostgreSQL while the order total kept 6dp, so
/// per-method reconciliation drifted. Widen it exactly like the order
/// total in 000010: decimal(18,6), existing values convert exactly.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("order_payments", |t| {
            t.decimal("amount", 18, 6).change();
        })
        .await?;
    Ok(())
}
