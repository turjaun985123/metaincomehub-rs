use laravel::db::Transaction;

/// User order 2026-12-09: price tiers are entered in K with up to 6
/// decimal places (a tier may start at 1.000001K = 1000.001 raw coins),
/// which the integer bound columns cannot represent. The bounds keep
/// their raw-coin semantics but widen to decimal(18,6), so existing
/// integer rows convert exactly (1000 stays 1000.000000 raw = 1K). The
/// per-K and per-OK prices widen from (10,2) to (16,6) so 6-decimal
/// prices store exactly, and order totals widen from (12,2) to (18,6)
/// so a total computed from a 6dp price is not rounded to 2dp on save.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("price_tiers", |t| {
            t.decimal("min_amount", 18, 6).change();
            t.decimal("max_amount", 18, 6).change();
            t.decimal("price_per_k", 16, 6).change();
        })
        .await?;
    tx.schema()
        .alter("session_pricing_tiers", |t| {
            t.decimal("price_per_ok", 16, 6).change();
        })
        .await?;
    tx.schema()
        .alter("orders", |t| {
            t.decimal("total_amount", 18, 6).change();
        })
        .await?;
    Ok(())
}
