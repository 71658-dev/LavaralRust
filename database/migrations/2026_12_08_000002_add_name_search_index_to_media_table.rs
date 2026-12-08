use laravel::db::AnyTransaction;

/// The library searches file names with `ilike '%…%'`, which a b-tree can't serve. A trigram index can.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("CREATE EXTENSION IF NOT EXISTS pg_trgm").statement().await?;
    tx.query("CREATE INDEX media_original_name_trgm ON media USING GIN (original_name gin_trgm_ops)")
        .statement()
        .await?;

    Ok(())
}
