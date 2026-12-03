use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("media", |table| {
            table.id();
            table.string("path").unique();
            table.string("original_name");
            table.string("mime").length(100);
            table.big_integer("size");
            table.foreign_id("uploaded_by").nullable().references("users").null_on_delete();
            table.timestamps();
        })
        .await
}
