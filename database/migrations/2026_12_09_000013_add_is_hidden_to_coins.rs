use laravel::db::Transaction;

/// Hide coin (user order 2026-12-09): a per-coin `is_hidden` flag,
/// toggled from the admin Coins list exactly like the sender-token
/// toggle. A hidden coin is excluded from every public surface (home
/// list, detail, price calculation, ordering — it behaves like an
/// inactive coin there) and moves to a separate "Hidden coins" section
/// in the admin list, from where it can be unhidden. Independent of
/// `is_active`, which keeps its existing master on/off semantics.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("coins", |t| {
            t.boolean("is_hidden").default(false);
        })
        .await?;
    Ok(())
}
