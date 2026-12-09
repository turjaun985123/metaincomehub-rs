use laravel::db::Transaction;

/// Telegram-based forgot-password for the web admin panel (user order
/// 2026-12-09). A reset request stores only the SHA-256 hash of the
/// 6-digit code sent to the admin's linked Telegram account; the code
/// expires after 10 minutes, allows at most 5 verification attempts,
/// and is single-use (`used_at`).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("admin_password_resets", |t| {
            t.id();
            t.foreign_id("user_id").constrained().cascade_on_delete();
            t.string("code_hash");
            t.timestamp("expires_at");
            t.big_integer("attempts").default(0);
            t.timestamp("used_at").nullable();
            t.timestamps();
        })
        .await?;
    Ok(())
}
