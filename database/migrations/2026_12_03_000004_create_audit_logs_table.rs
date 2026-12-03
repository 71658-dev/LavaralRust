use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.string("action").length(50);
            table.string("subject_type").length(50).nullable();
            table.big_integer("subject_id").nullable();
            table.string("ip").length(45).nullable();
            table.text("detail").nullable();
            table.timestamps();
            table.index(["user_id", "created_at"]);
        })
        .await
}
