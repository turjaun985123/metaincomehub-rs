use laravel::db::AnyTransaction;

/// `awaiting_confirmation` is 21 characters — one over the varchar(20)
/// the status column was created with in migration 000005, so creating
/// a bot broadcast failed at insert. Widen the column.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("broadcasts", |t| {
            t.string("status").length(40).default("draft").change();
        })
        .await?;
    Ok(())
}
