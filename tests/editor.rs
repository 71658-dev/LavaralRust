use app::models::{ContentType, Media, User};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn rich_text_fields_get_the_markdown_editor_and_file_picker(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let content_type = ContentType::factory().create().await?;

    app.get(format!("/admin/content-types/{}/entries/create", content_type.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see_html("data-md-editor")
        .assert_see_html(r#"name="fields[body]""#)
        .assert_see_html(r#"data-md-action="file""#)
        .assert_see_html("data-file-picker");
    Ok(())
}

#[laravel::test]
async fn the_preview_renders_markdown_as_the_site_does(app: Application) {
    let user = User::factory().create().await.unwrap();

    app.post("/admin/markdown-previews")
        .acting_as(&user)
        .form([(
            "markdown",
            "**Hello** <script>alert(1)</script>\n\n![Harbour](/storage/media/a.png)",
        )])
        .await
        .assert_ok()
        .assert_see_html("<strong>Hello</strong>")
        .assert_see_html(r#"<img src="/storage/media/a.png" alt="Harbour">"#)
        .assert_dont_see_html("<script>");
}

#[laravel::test]
async fn guests_cannot_render_previews(app: Application) {
    app.post("/admin/markdown-previews")
        .form([("markdown", "Hi")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn the_picker_lists_the_library_as_json(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .attach("files[]", Attachment::fake_image("harbour.png", 20, 20))
        .attach(
            "files[]",
            Attachment::from_data(b"%PDF-1.4\n%fake\n".to_vec(), "minutes.pdf"),
        )
        .await
        .assert_valid(&[]);

    app.get("/admin/media?show=images")
        .acting_as(&user)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.original_name", "harbour.png")
        .assert_json_path("data.0.kind", "image")
        .assert_json_path("has_more", false);
    Ok(())
}

#[laravel::test]
async fn files_uploaded_from_the_editor_come_back_as_json(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .header("accept", "application/json")
        .attach(
            "files[]",
            Attachment::from_data(b"%PDF-1.4\n%fake\n".to_vec(), "minutes.pdf"),
        )
        .await
        .assert_ok()
        .assert_json_path("data.0.original_name", "minutes.pdf")
        .assert_json_path("data.0.kind", "pdf")
        .assert_json_path_where("data.0.url", |url: String| url.ends_with(".pdf"));
    let media = Media::query().first().await?.expect("the PDF was stored");
    disk.assert_exists(&media.path).await;

    app.post("/admin/media")
        .acting_as(&user)
        .header("accept", "application/json")
        .attach("files[]", Attachment::from_data(b"<svg></svg>".to_vec(), "x.svg"))
        .await
        .assert_unprocessable()
        .assert_invalid(&["files.0"]);
    Ok(())
}
