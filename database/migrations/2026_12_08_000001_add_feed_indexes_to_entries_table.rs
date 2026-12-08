use laravel::db::AnyTransaction;

/// Public listings filter by language and status (and type), then sort newest first. These indexes
/// cover the sort too, so a page reads its rows in order instead of sorting every match...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("entries", |table| {
            table.drop_index("entries_locale_status_index");
            table.drop_index("entries_content_type_id_status_index");
            table.index(["locale", "status", "published_at", "id"]);
            table.index(["content_type_id", "locale", "status", "published_at", "id"]);
        })
        .await
}
