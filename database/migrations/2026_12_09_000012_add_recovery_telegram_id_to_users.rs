use laravel::db::Transaction;

/// Telegram-based forgot password, the user's own design (2026-12-09):
/// each admin saves a recovery Telegram ID on their account ahead of
/// time (Dashboard → Security card); the unlinked recovery page at
/// /admin/forgottenpassword sends the one-time reset code to this
/// saved ID. Null = no recovery target saved (nothing is ever sent).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |t| {
            t.big_integer("recovery_telegram_id").nullable();
        })
        .await?;
    Ok(())
}
