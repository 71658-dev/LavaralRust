use app::models::{Media, User};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn images_are_stored_under_a_random_name(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .attach("file", Attachment::fake_image("../../evil name.png", 40, 40))
        .await
        .assert_valid(&[])
        .assert_redirect();

    let media = Media::query().first().await?.expect("media row was created");
    assert!(media.path.starts_with("media/"));
    assert!(!media.path.contains("evil"));
    disk.assert_exists(&media.path).await;

    app.get("/admin/media").acting_as(&user).await.assert_ok().assert_see("evil name.png");
    Ok(())
}

#[laravel::test]
async fn non_images_are_rejected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .attach("file", Attachment::from_data(b"<svg onload=alert(1)></svg>".to_vec(), "x.svg"))
        .await
        .assert_invalid(&["file"]);

    app.assert_database_count("media", 0).await;
    Ok(())
}
