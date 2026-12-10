use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("menu_items", |table| {
            table.id();
            table.string("locale").length(10).default("en");
            table.foreign_id("parent_id").nullable().references("menu_items").cascade_on_delete();
            table.string("label").length(100);
            table.string("link_type").length(20);
            table.foreign_id("page_id").nullable().constrained().null_on_delete();
            table.foreign_id("content_type_id").nullable().constrained().null_on_delete();
            table.string("url").length(500).nullable();
            table.integer("position").default(0);
            table.timestamps();
            table.index(["locale", "parent_id", "position"]);
        })
        .await
}
