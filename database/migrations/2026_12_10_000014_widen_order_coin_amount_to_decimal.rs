use laravel::db::Transaction;

/// Audit fix wave 1 (B-H1, 2026-12-10): the order amount was parsed
/// through f64 and truncated to an integer on the way in, so a tier
/// starting at 1.000001K (= 1000.001 raw coins) could never be bought
/// at its own start and fractional amounts silently lost coins.
/// Mirror migration 000010: widen `orders.coin_amount` to
/// decimal(18,6) so the raw amount is exact end-to-end, like the tier
/// bounds already are. Existing integer rows convert exactly
/// (5000 stays 5000.000000 raw = 5K).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |t| {
            t.decimal("coin_amount", 18, 6).change();
        })
        .await?;
    Ok(())
}
