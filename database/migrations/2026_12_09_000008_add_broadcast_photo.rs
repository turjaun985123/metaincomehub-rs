use laravel::db::AnyTransaction;

/// User order 2026-12-09 (workstream J): photo broadcasts. The photo is
/// uploaded once by the bot to Telegram Group 1 at compose time and the
/// returned `file_id` is stored here; deliveries then send that file_id
/// via sendPhoto with the broadcast `text` as the caption. Null = a
/// plain text broadcast.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("broadcasts", |t| {
            t.text("photo_file_id").nullable();
        })
        .await?;
    Ok(())
}
