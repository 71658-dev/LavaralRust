use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("content_types", |table| {
            table.id();
            table.string("name").length(100);
            table.string("slug").length(100).unique();
            table.text("description").nullable();
            table.jsonb("fields").default("[]");
            table.timestamps();
        })
        .await
}
