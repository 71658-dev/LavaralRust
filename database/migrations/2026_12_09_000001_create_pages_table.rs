use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pages", |table| {
            table.id();
            table.string("title");
            table.string("slug").length(200);
            table.string("locale").length(10).default("en");
            table.text("body").default("");
            table.string("status").length(20).default("draft");
            table.timestamp("published_at").nullable();
            table.timestamps();
            table.unique(["locale", "slug"]);
        })
        .await
}
