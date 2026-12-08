use app::models::{Entry, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_dashboard_counts_published_entries_and_drafts(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    Entry::factory().published().count(2).create().await?;
    Entry::factory().create().await?;

    app.get("/admin")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("2 published")
        .assert_see("1 draft");
    Ok(())
}

#[laravel::test]
async fn an_empty_site_counts_zero_of_each(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("0 published")
        .assert_see("0 drafts");
    Ok(())
}
