use app::models::{ContentType, Entry, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn authors_cannot_manage_schemas_or_users(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;

    app.get("/admin/content-types")
        .acting_as(&author)
        .await
        .assert_forbidden();
    app.get("/admin/users").acting_as(&author).await.assert_forbidden();
    app.post("/admin/content-types")
        .acting_as(&author)
        .form([("name", "Hack"), ("slug", "hack")])
        .await
        .assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn editors_cannot_manage_users_either(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.get("/admin/users").acting_as(&editor).await.assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn authors_cannot_edit_someone_elses_entry(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let other = User::factory().create().await?;
    let content_type = ContentType::factory().create().await?;
    let entry = create!(Entry::factory() { content_type: &content_type, author_id: Some(other.id) }).await?;

    app.get(format!(
        "/admin/content-types/{}/entries/{}/edit",
        content_type.id, entry.id
    ))
    .acting_as(&author)
    .await
    .assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn authors_cannot_publish_but_editors_can(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let editor = User::factory().editor().create().await?;
    let content_type = ContentType::factory().create().await?;
    let uri = format!("/admin/content-types/{}/entries", content_type.id);

    app.post(&uri)
        .acting_as(&author)
        .form([("title", "Mine"), ("slug", "mine"), ("status", "published")])
        .await
        .assert_invalid(&["status"]);

    app.post(&uri)
        .acting_as(&editor)
        .form([("title", "Theirs"), ("slug", "theirs"), ("status", "published")])
        .await
        .assert_redirect();

    app.assert_database_has("entries", json!({ "slug": "theirs", "status": "published" }))
        .await;
    app.assert_database_missing("entries", json!({ "slug": "mine" })).await;
    Ok(())
}

#[laravel::test]
async fn entries_are_only_reachable_through_their_own_type(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let first = ContentType::factory().create().await?;
    let second = ContentType::factory().create().await?;
    let entry = create!(Entry::factory() { content_type: &first }).await?;

    app.get(format!("/admin/content-types/{}/entries/{}/edit", second.id, entry.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn the_admin_sidebar_marks_the_current_section_and_hides_admin_links(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let author = User::factory().create().await?;

    app.get("/admin/media")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see_html(r#"href="/admin/media" class="admin-nav-link" aria-current="page""#)
        .assert_see_html(r#"href="/admin/users""#);
    app.get("/admin/media")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_dont_see_html(r#"href="/admin/users""#);
    Ok(())
}

#[laravel::test]
async fn the_dashboard_links_recent_entries_only_to_editors_who_may_edit_them(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let author = User::factory().create().await?;
    let content_type = ContentType::factory().create().await?;
    let entry = create!(Entry::factory() { content_type: &content_type, author_id: Some(admin.id) }).await?;
    let edit_url = format!("/admin/content-types/{}/entries/{}/edit", content_type.id, entry.id);

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see(&entry.title)
        .assert_see(&edit_url)
        .assert_see("Users");
    app.get("/admin")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_see(&entry.title)
        .assert_dont_see(&edit_url)
        .assert_dont_see_html(r#"<span class="text-sm font-medium text-muted">Users</span>"#);
    Ok(())
}

#[laravel::test]
async fn authors_cannot_translate_someone_elses_entry(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let other = User::factory().create().await?;
    let content_type = ContentType::factory().create().await?;
    let draft = create!(Entry::factory() {
        content_type: &content_type,
        author_id: Some(other.id),
        data: json!({ "body": "Not announced yet" }),
    })
    .await?;
    let uri = format!("/admin/content-types/{}/entries", content_type.id);
    let source = draft.id.to_string();

    app.get(format!("{uri}/create?translation_of={source}&locale=zh-TW"))
        .acting_as(&author)
        .await
        .assert_forbidden()
        .assert_dont_see("Not announced yet");
    app.post(&uri)
        .acting_as(&author)
        .form([
            ("title", "Mine"),
            ("slug", "mine"),
            ("status", "draft"),
            ("locale", "zh-TW"),
            ("translation_of", source.as_str()),
        ])
        .await
        .assert_forbidden();
    app.assert_database_count("entries", 1).await;

    let own = create!(Entry::factory() { content_type: &content_type, author_id: Some(author.id) }).await?;
    app.get(format!("{uri}/create?translation_of={}&locale=zh-TW", own.id))
        .acting_as(&author)
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn authors_can_open_but_not_change_their_published_entries(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let editor = User::factory().editor().create().await?;
    let content_type = ContentType::factory().create().await?;
    let entry =
        create!(Entry::factory().published() { content_type: &content_type, author_id: Some(author.id) }).await?;
    let base = format!("/admin/content-types/{}/entries", content_type.id);
    let uri = format!("{base}/{}", entry.id);
    let taken_down = [
        ("title", "Taken down"),
        ("slug", entry.slug.as_str()),
        ("status", "draft"),
    ];

    app.get(format!("{uri}/edit"))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_see("This entry is published, so only an editor can change it.")
        .assert_dont_see_html(">Save</button>")
        .assert_see(&format!("create?translation_of={}&amp;locale=zh-TW", entry.id));
    app.get(format!("{base}/create?translation_of={}&locale=zh-TW", entry.id))
        .acting_as(&author)
        .await
        .assert_ok();

    app.put(&uri)
        .acting_as(&author)
        .form(taken_down)
        .await
        .assert_forbidden();
    app.delete(&uri).acting_as(&author).await.assert_forbidden();
    app.assert_database_has("entries", json!({ "id": entry.id, "status": "published" }))
        .await;

    app.put(&uri)
        .acting_as(&editor)
        .form(taken_down)
        .await
        .assert_valid(&[])
        .assert_redirect();
    app.assert_database_has("entries", json!({ "id": entry.id, "status": "draft" }))
        .await;
    Ok(())
}
