use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("entries", |table| {
            table.string("locale").length(10).default("en");
        })
        .await?;

    // Entries sharing a translation group are the same piece of content in different languages...
    tx.query("ALTER TABLE entries ADD COLUMN translation_group uuid NOT NULL DEFAULT gen_random_uuid()")
        .statement()
        .await?;

    tx.schema()
        .alter("entries", |table| {
            table.drop_unique(["content_type_id", "slug"]);
            table.unique(["content_type_id", "locale", "slug"]);
            table.unique(["translation_group", "locale"]);
            table.index(["locale", "status"]);
        })
        .await
}
