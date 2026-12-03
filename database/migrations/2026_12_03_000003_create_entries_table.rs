use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("entries", |table| {
            table.id();
            table.foreign_id("content_type_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("slug").length(200);
            table.string("status").length(20).default("draft");
            table.jsonb("data").default("{}");
            table.foreign_id("author_id").nullable().references("users").null_on_delete();
            table.timestamp("published_at").nullable();
            table.timestamps();
            table.unique(["content_type_id", "slug"]);
            table.index(["content_type_id", "status"]);
        })
        .await?;

    tx.query("CREATE INDEX entries_data_gin ON entries USING GIN (data jsonb_path_ops)")
        .statement()
        .await?;

    Ok(())
}
