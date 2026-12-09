use laravel::db::AnyTransaction;

/// User order 2026-12-09: coin photos live on Telegram, not on local
/// disk — an upload is sent by the bot to Telegram Group 1 and the
/// returned `file_id` is stored here. `image_path` (migration 000004)
/// stays as a legacy fallback for the one pre-existing local upload.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("coins", |t| {
            t.text("image_file_id").nullable();
        })
        .await?;
    Ok(())
}
