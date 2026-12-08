use app::models::{ContentType, Entry, EntryStatus, FieldDef, FieldKind, Media, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn product_type(app: &Application, admin: &User) -> laravel::Result<ContentType> {
    app.post("/admin/content-types")
        .acting_as(admin)
        .form([
            ("name", "Product"),
            ("slug", "products"),
            ("fields[0][key]", "price"),
            ("fields[0][label]", "Price"),
            ("fields[0][kind]", "number"),
            ("fields[0][required]", "1"),
            ("fields[1][key]", "colour"),
            ("fields[1][label]", "Colour"),
            ("fields[1][kind]", "select"),
            ("fields[1][options]", "red, blue"),
            ("fields[2][key]", "body"),
            ("fields[2][label]", "Body"),
            ("fields[2][kind]", "rich_text"),
        ])
        .await
        .assert_valid(&[])
        .assert_redirect();

    Ok(ContentType::first_where(ContentType::slug.eq("products"))
        .await?
        .expect("content type was created"))
}

#[laravel::test]
async fn admins_define_content_types_with_custom_fields(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let products = product_type(&app, &admin).await?;

    let keys: Vec<_> = products.field_defs().iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["price", "colour", "body"]);
    assert_eq!(products.field_defs()[1].options, ["red", "blue"]);
    Ok(())
}

#[laravel::test]
async fn field_keys_are_validated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/content-types")
        .acting_as(&admin)
        .form([
            ("name", "Bad"),
            ("slug", "bad"),
            ("fields[0][key]", "Not Valid!"),
            ("fields[0][label]", "X"),
            ("fields[0][kind]", "text"),
            ("fields[1][key]", "dup"),
            ("fields[1][label]", "A"),
            ("fields[1][kind]", "text"),
            ("fields[2][key]", "dup"),
            ("fields[2][label]", "B"),
            ("fields[2][kind]", "text"),
            ("fields[3][key]", "pick"),
            ("fields[3][label]", "Pick"),
            ("fields[3][kind]", "select"),
        ])
        .await
        .assert_invalid(&["fields.0.key", "fields.2.key", "fields.3.options"]);
    Ok(())
}

#[laravel::test]
async fn entries_are_validated_against_their_schema(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let products = product_type(&app, &admin).await?;
    let uri = format!("/admin/content-types/{}/entries", products.id);

    app.post(&uri)
        .acting_as(&admin)
        .form([
            ("title", "Lamp"),
            ("slug", "lamp"),
            ("status", "draft"),
            ("fields[price]", "cheap"),
            ("fields[colour]", "green"),
        ])
        .await
        .assert_invalid(&["fields.price", "fields.colour"]);

    app.post(&uri)
        .acting_as(&admin)
        .form([
            ("title", "Lamp"),
            ("slug", "lamp"),
            ("status", "draft"),
            ("fields[colour]", "red"),
        ])
        .await
        .assert_invalid(&["fields.price"]);

    app.post(&uri)
        .acting_as(&admin)
        .form([
            ("title", "Lamp"),
            ("slug", "lamp"),
            ("status", "draft"),
            ("fields[price]", "19.99"),
            ("fields[colour]", "red"),
            ("fields[sneaky]", "dropped"),
        ])
        .await
        .assert_valid(&[])
        .assert_redirect();

    let entry = Entry::first_where(Entry::slug.eq("lamp"))
        .await?
        .expect("entry was created");
    assert_eq!(entry.data, json!({ "price": 19.99, "colour": "red" }));
    assert_eq!(entry.status, EntryStatus::Draft);
    assert_eq!(entry.author_id, Some(admin.id));
    Ok(())
}

#[laravel::test]
async fn slugs_are_unique_per_type(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let first = ContentType::factory().create().await?;
    let second = ContentType::factory().create().await?;
    create!(Entry::factory() { content_type: &first, slug: "taken" }).await?;

    app.post(format!("/admin/content-types/{}/entries", first.id))
        .acting_as(&admin)
        .form([("title", "Again"), ("slug", "taken"), ("status", "draft")])
        .await
        .assert_invalid(&["slug"]);

    app.post(format!("/admin/content-types/{}/entries", second.id))
        .acting_as(&admin)
        .form([("title", "Elsewhere"), ("slug", "taken"), ("status", "draft")])
        .await
        .assert_valid(&[]);
    Ok(())
}

#[laravel::test]
async fn drafts_are_hidden_and_published_entries_render_safely(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let products = product_type(&app, &admin).await?;
    let uri = format!("/admin/content-types/{}/entries", products.id);

    app.post(&uri)
        .acting_as(&admin)
        .form([
            ("title", "Hidden"),
            ("slug", "hidden"),
            ("status", "draft"),
            ("fields[price]", "1"),
        ])
        .await
        .assert_valid(&[]);

    app.post(&uri)
        .acting_as(&admin)
        .form([
            ("title", "Shown <b>bold</b>"),
            ("slug", "shown"),
            ("status", "published"),
            ("fields[price]", "42"),
            ("fields[body]", "**Great** lamp<script>alert('x')</script>"),
        ])
        .await
        .assert_valid(&[]);

    app.get("/content/products/hidden").await.assert_not_found();

    app.get("/content/products/shown")
        .await
        .assert_ok()
        .assert_see("Shown &lt;b&gt;bold&lt;/b&gt;")
        .assert_see_html("<strong>Great</strong>")
        .assert_dont_see("<script>alert")
        .assert_see("42");

    app.get("/")
        .await
        .assert_ok()
        .assert_see("/content/products/shown")
        .assert_dont_see("/content/products/hidden");
    app.get("/content/products")
        .await
        .assert_ok()
        .assert_see("/content/products/shown");
    Ok(())
}

#[laravel::test]
async fn the_entry_form_renders_every_field_kind(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let products = product_type(&app, &admin).await?;

    app.get(format!("/admin/content-types/{}/entries/create", products.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("fields[price]")
        .assert_see("fields[colour]");

    app.get(format!("/admin/content-types/{}/edit", products.id))
        .acting_as(&admin)
        .await
        .assert_ok();
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Product");
    Ok(())
}

#[laravel::test]
async fn saving_keeps_the_values_of_removed_fields(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let products = product_type(&app, &admin).await?;
    let entry = create!(Entry::factory() {
        content_type: &products,
        data: json!({ "price": 5, "subtitle": "From a field that was removed" }),
    })
    .await?;

    app.put(format!("/admin/content-types/{}/entries/{}", products.id, entry.id))
        .acting_as(&admin)
        .form([
            ("title", "Renamed"),
            ("slug", entry.slug.as_str()),
            ("status", "draft"),
            ("fields[price]", "7"),
        ])
        .await
        .assert_valid(&[])
        .assert_redirect();

    let saved = Entry::find(entry.id).await?.expect("entry still exists");
    assert_eq!(
        saved.data,
        json!({ "price": 7, "subtitle": "From a field that was removed" })
    );
    Ok(())
}

async fn image(name: &str) -> laravel::Result<Media> {
    let path = format!("media/{name}");
    create!(Media {
        path,
        original_name: name,
        mime: "image/png",
        size: 100,
        uploaded_by: None
    })
    .await
}

#[laravel::test]
async fn the_image_picker_keeps_an_older_image_the_entry_uses(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let cover = FieldDef {
        key: "cover".into(),
        label: "Cover".into(),
        label_zh_tw: None,
        kind: FieldKind::Media,
        required: false,
        help: None,
        options: vec![],
        max_length: None,
        target_type_id: None,
    };
    let content_type = create!(ContentType::factory() { fields: Json(vec![cover]) }).await?;
    let oldest = image("oldest.png").await?;
    for n in 0..200 {
        image(&format!("{n}.png")).await?;
    }
    let entry = create!(Entry::factory() { content_type: &content_type, data: json!({ "cover": oldest.id }) }).await?;

    // The picker lists the newest 200 images, so without the entry's own image it would save as empty
    app.get(format!(
        "/admin/content-types/{}/entries/{}/edit",
        content_type.id, entry.id
    ))
    .acting_as(&admin)
    .await
    .assert_ok()
    .assert_see_html(&format!(r#"<option value="{}" data-preview="#, oldest.id))
    .assert_see_html(r#"selected>oldest.png</option>"#)
    .assert_see_html(r#"media/oldest.png" alt="" class="media-preview""#);
    Ok(())
}

#[laravel::test]
async fn the_entry_list_searches_titles_and_filters_by_status(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let content_type = ContentType::factory().create().await?;
    create!(Entry::factory().published() { content_type: &content_type, title: "Spring launch" }).await?;
    create!(Entry::factory() { content_type: &content_type, title: "Spring draft" }).await?;
    create!(Entry::factory().published() { content_type: &content_type, title: "Autumn notes" }).await?;
    let uri = format!("/admin/content-types/{}/entries", content_type.id);

    app.get(format!("{uri}?search=spring"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Spring launch")
        .assert_see("Spring draft")
        .assert_dont_see("Autumn notes");

    app.get(format!("{uri}?search=spring&status=draft"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Spring draft")
        .assert_dont_see("Spring launch");

    app.get(format!("{uri}?search=winter"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("No entries match.");
    Ok(())
}

#[laravel::test]
async fn the_link_picker_lists_entries_by_title_and_keeps_the_linked_one(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let guides = create!(ContentType::factory() { slug: "guides" }).await?;
    let link = FieldDef {
        key: "see_also".into(),
        label: "See also".into(),
        label_zh_tw: None,
        kind: FieldKind::Relation,
        required: false,
        help: None,
        options: vec![],
        max_length: None,
        target_type_id: Some(guides.id),
    };
    let articles = create!(ContentType::factory() { fields: Json(vec![link]) }).await?;
    let linked = create!(Entry::factory() { content_type: &guides, title: "Zebra care" }).await?;
    create!(Entry::factory() { content_type: &guides, title: "Aardvark care" }).await?;
    create!(Entry::factory() { content_type: &articles, title: "Not a guide" }).await?;
    let entry = create!(Entry::factory() { content_type: &articles, data: json!({ "see_also": linked.id }) }).await?;

    app.get(format!(
        "/admin/content-types/{}/entries/{}/edit",
        articles.id, entry.id
    ))
    .acting_as(&admin)
    .await
    .assert_ok()
    .assert_see_in_order(&["Aardvark care", "Zebra care"])
    .assert_see_html(&format!(
        r#"<option value="{}" selected>Zebra care</option>"#,
        linked.id
    ))
    .assert_dont_see("Not a guide");
    Ok(())
}

#[laravel::test]
async fn fields_take_an_optional_chinese_label_shown_in_the_chinese_admin(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/content-types")
        .acting_as(&admin)
        .form([
            ("name", "Recipe"),
            ("slug", "recipes"),
            ("fields[0][key]", "serves"),
            ("fields[0][label]", "Serves"),
            ("fields[0][label_zh_tw]", "份量"),
            ("fields[0][kind]", "number"),
            ("fields[1][key]", "notes"),
            ("fields[1][label]", "Notes"),
            ("fields[1][label_zh_tw]", "  "),
            ("fields[1][kind]", "text"),
        ])
        .await
        .assert_valid(&[])
        .assert_redirect();

    let recipes = ContentType::first_where(ContentType::slug.eq("recipes"))
        .await?
        .expect("content type was created");
    assert_eq!(recipes.field_defs()[0].label_zh_tw.as_deref(), Some("份量"));
    assert_eq!(recipes.field_defs()[1].label_zh_tw, None);

    let uri = format!("/admin/content-types/{}/entries/create", recipes.id);
    app.get(&uri)
        .acting_as(&admin)
        .with_session(json!({ "locale": "en" }))
        .await
        .assert_ok()
        .assert_see("Serves")
        .assert_dont_see("份量");
    app.get(&uri)
        .acting_as(&admin)
        .with_session(json!({ "locale": "zh-TW" }))
        .await
        .assert_ok()
        .assert_see_in_order(&["份量", "Notes"]);
    Ok(())
}
