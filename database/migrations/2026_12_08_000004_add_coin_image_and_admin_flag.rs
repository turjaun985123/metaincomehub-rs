use laravel::db::Transaction;

/// Live-only feature (post-zip update, user screenshot 2026-12-08): coins
/// carry a custom uploaded photo shown on the store cards. Plus the
/// `is_admin` flag that gates the custom admin panel (and the bot /admin
/// login) — the framework scaffold has no staff flag.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("coins", |t| {
            t.string("image_path").length(255).nullable();
        })
        .await?;
    tx.schema()
        .alter("users", |t| {
            t.boolean("is_admin").default(false);
        })
        .await?;
    Ok(())
}
