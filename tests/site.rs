use laravel::testing::prelude::*;

#[laravel::test]
async fn the_home_page_renders(app: Application) {
    app.get("/").await.assert_ok().assert_see("Nothing has been published yet.");
}

#[laravel::test]
async fn unknown_pages_use_the_custom_404(app: Application) {
    app.get("/content/nope/nothing").await.assert_not_found().assert_see("Page not found");
    app.get("/no/such/page").await.assert_not_found();
}

#[laravel::test]
async fn the_health_check_responds(app: Application) {
    app.get("/up").await.assert_ok();
}
