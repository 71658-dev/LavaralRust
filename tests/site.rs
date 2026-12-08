use app::models::{ContentType, Entry, FieldDef, FieldKind, Media, User};
use app::support::i18n::Locale;
use laravel::db::Json;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::json;

async fn articles() -> laravel::Result<ContentType> {
    let field = |key: &str, kind, options: &[&str]| FieldDef {
        key: key.into(),
        label: key.into(),
        label_zh_tw: None,
        kind,
        required: false,
        help: None,
        options: options.iter().map(|option| option.to_string()).collect(),
        max_length: None,
        target_type_id: None,
    };
    let fields = Json(vec![
        field("summary", FieldKind::Textarea, &[]),
        field("body", FieldKind::RichText, &[]),
        field("published_on", FieldKind::Date, &[]),
        field("category", FieldKind::Select, &["News", "Guide", "Opinion"]),
    ]);

    create!(ContentType::factory() { name: "Article", slug: "articles", fields }).await
}

#[laravel::test]
async fn the_home_page_renders(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_see("Nothing has been published in this language yet.")
        .assert_dont_see("Switch to");
}

#[laravel::test]
async fn an_empty_language_offers_the_languages_that_have_content(app: Application) -> laravel::Result<()> {
    Entry::factory().published().create().await?;

    app.get("/zh-TW")
        .await
        .assert_ok()
        .assert_see("這個語言還沒有發布任何內容。")
        .assert_see("切換到 English")
        .assert_see_html(r#"name="to" value="/""#);
    Ok(())
}

#[laravel::test]
async fn unknown_pages_use_the_custom_404(app: Application) {
    app.get("/content/nope/nothing")
        .await
        .assert_not_found()
        .assert_see("Page not found");
    app.get("/no/such/page").await.assert_not_found();
}

#[laravel::test]
async fn the_health_check_responds(app: Application) {
    app.get("/up").await.assert_ok();
}

#[laravel::test]
async fn public_files_still_load_beside_language_prefixes(app: Application) {
    app.get("/favicon.ico").await.assert_ok();
    app.get("/zh-TW/no/such/page").await.assert_not_found();
}

#[laravel::test]
async fn starter_endpoints_are_not_exposed(app: Application) {
    app.get("/api/version").await.assert_not_found();
    app.post("/broadcasting/auth").await.assert_not_found();
}

#[laravel::test]
async fn one_address_cannot_flood_the_site(app: Application) {
    app.freeze_time();
    for _ in 0..120 {
        app.get("/").await.assert_ok();
    }

    // Turned away before a session starts, so a flood leaves no session rows behind.
    app.get("/")
        .await
        .assert_too_many_requests()
        .assert_header_missing("set-cookie");
}

#[laravel::test]
async fn the_home_page_features_the_newest_entry_and_filters_by_category(app: Application) -> laravel::Result<()> {
    let articles = articles().await?;
    let now = laravel::now();
    let entry = |title: &'static str, category: &str, days_ago: i64| {
        create!(Entry::factory().published() {
            content_type: &articles,
            title: title,
            published_at: now.minus(days_ago.days()),
            data: json!({ "category": category, "summary": format!("About {title}") }),
        })
    };
    entry("Older news", "News", 3).await?;
    entry("A guide", "Guide", 2).await?;
    entry("Fresh news", "News", 1).await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Latest",
            "Fresh news",
            "About Fresh news",
            "All articles",
            "A guide",
            "Older news",
        ])
        .assert_see_html(r#"href="/?category=Guide""#);

    app.get("/?category=Guide")
        .await
        .assert_ok()
        .assert_see("A guide")
        .assert_dont_see("Older news");
    app.get("/?category=Opinion")
        .await
        .assert_ok()
        .assert_see("No articles in this category yet.");
    Ok(())
}

#[laravel::test]
async fn listings_show_the_authors_publication_date_and_translated_categories(app: Application) -> laravel::Result<()> {
    let articles = articles().await?;
    create!(Entry::factory().published() {
        content_type: &articles,
        title: "文章",
        locale: Locale::ZhTw,
        data: json!({ "category": "Guide", "published_on": "2025-06-01" }),
    })
    .await?;

    app.get("/zh-TW")
        .await
        .assert_ok()
        .assert_see("2025-06-01")
        .assert_see("教學")
        .assert_see("2025年6月1日");
    Ok(())
}

#[laravel::test]
async fn an_article_suggests_the_previous_one_in_its_language(app: Application) -> laravel::Result<()> {
    let articles = articles().await?;
    let now = laravel::now();
    create!(Entry::factory().published() { content_type: &articles, title: "Earlier post", published_at: now.minus(2.days()) })
        .await?;
    create!(Entry::factory().published() {
        content_type: &articles,
        title: "較早的中文文章",
        locale: Locale::ZhTw,
        published_at: now.minus(1.days()),
    })
    .await?;
    let latest = create!(Entry::factory().published() {
        content_type: &articles,
        title: "Latest post",
        slug: "latest-post",
        data: json!({ "summary": "The standfirst.", "body": "Hello **there**.", "category": "Opinion" }),
    })
    .await?;

    app.get(format!("/content/articles/{}", latest.slug))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Opinion",
            "Latest post",
            "The standfirst.",
            "<strong>there</strong>",
            "Read next",
            "Earlier post",
        ])
        .assert_dont_see("較早的中文文章");
    Ok(())
}

#[laravel::test]
async fn url_fields_only_link_to_web_addresses(app: Application) -> laravel::Result<()> {
    let website = FieldDef {
        key: "website".into(),
        label: "Website".into(),
        label_zh_tw: None,
        kind: FieldKind::Url,
        required: false,
        help: None,
        options: vec![],
        max_length: None,
        target_type_id: None,
    };
    let links = create!(ContentType::factory() { slug: "links", fields: Json(vec![website]) }).await?;
    // Saved while the field still held plain text, before an admin turned it into a URL field
    let data = json!({ "website": "javascript:alert(1)" });
    create!(Entry::factory().published() { content_type: &links, slug: "old-text", data }).await?;

    app.get("/content/links/old-text")
        .await
        .assert_ok()
        .assert_see("javascript:alert(1)")
        .assert_dont_see_html(r#"href="javascript:"#);
    Ok(())
}

#[laravel::test]
async fn a_filtered_list_still_features_the_newest_entry_and_later_pages_skip_it(
    app: Application,
) -> laravel::Result<()> {
    let articles = articles().await?;
    let now = laravel::now();
    for n in 1..=11 {
        let category = if n == 1 { "Guide" } else { "News" };
        create!(Entry::factory().published() {
            content_type: &articles,
            title: format!("Post number {n:02}"),
            published_at: now.minus((20 - n).days()),
            data: json!({ "category": category }),
        })
        .await?;
    }

    app.get("/?category=Guide")
        .await
        .assert_ok()
        .assert_see_in_order(&["Latest", "Post number 11", "Post number 01"])
        .assert_dont_see("Post number 05");
    app.get("/?page=2")
        .await
        .assert_ok()
        .assert_see("Post number 01")
        .assert_dont_see("Post number 11");
    Ok(())
}

#[laravel::test]
async fn new_categories_appear_once_their_content_type_is_saved(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let articles = articles().await?;
    create!(Entry::factory().published() { content_type: &articles }).await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_see_html(r#"href="/?category=Guide""#)
        .assert_dont_see_html(r#"href="/?category=Recipes""#);

    app.put(format!("/admin/content-types/{}", articles.id))
        .acting_as(&admin)
        .form([
            ("name", "Article"),
            ("slug", "articles"),
            ("fields[0][key]", "category"),
            ("fields[0][label]", "Category"),
            ("fields[0][kind]", "select"),
            ("fields[0][options]", "Guide, Recipes"),
        ])
        .await
        .assert_valid(&[]);

    app.get("/")
        .await
        .assert_ok()
        .assert_see_html(r#"href="/?category=Recipes""#)
        .assert_dont_see_html(r#"href="/?category=News""#);
    Ok(())
}

#[laravel::test]
async fn linked_images_and_entries_render_in_the_readers_language(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let field = |key: &str, kind| FieldDef {
        key: key.into(),
        label: key.into(),
        label_zh_tw: None,
        kind,
        required: false,
        help: None,
        options: vec![],
        max_length: None,
        target_type_id: None,
    };
    let fields = Json(vec![
        field("cover", FieldKind::Media),
        field("diagram", FieldKind::Media),
        field("translated", FieldKind::Relation),
        field("untranslated", FieldKind::Relation),
    ]);
    let guides = create!(ContentType::factory() { slug: "guides", fields }).await?;
    let media = |name: &'static str| {
        create!(Media {
            path: format!("media/{name}"),
            original_name: name,
            mime: "image/png",
            size: 100,
            uploaded_by: None
        })
    };
    let (cover, diagram) = (media("cover.png").await?, media("diagram.png").await?);

    let original =
        create!(Entry::factory().published() { content_type: &guides, title: "Setup", slug: "setup" }).await?;
    create!(Entry::factory().published() {
        content_type: &guides,
        title: "安裝",
        slug: "setup",
        locale: Locale::ZhTw,
        translation_group: original.translation_group,
    })
    .await?;
    let english_only =
        create!(Entry::factory().published() { content_type: &guides, title: "Upgrading", slug: "upgrading" }).await?;
    create!(Entry::factory().published() {
        content_type: &guides,
        title: "指南",
        slug: "guide",
        locale: Locale::ZhTw,
        data: json!({
            "cover": cover.id,
            "diagram": diagram.id,
            "translated": original.id,
            "untranslated": english_only.id,
        }),
    })
    .await?;

    app.get("/zh-TW/content/guides/guide")
        .await
        .assert_ok()
        .assert_see_in_order(&["media/cover.png", "media/diagram.png", "安裝", "Upgrading"])
        .assert_see_html(r#"href="/zh-TW/content/guides/setup""#)
        .assert_see_html(r#"href="/content/guides/upgrading""#)
        .assert_dont_see(">Setup<");
    Ok(())
}

#[laravel::test]
async fn field_labels_follow_the_page_language(app: Application) -> laravel::Result<()> {
    let field = |key: &str, label: &str, label_zh_tw: Option<&str>| FieldDef {
        key: key.into(),
        label: label.into(),
        label_zh_tw: label_zh_tw.map(String::from),
        kind: FieldKind::Text,
        required: false,
        help: None,
        options: vec![],
        max_length: None,
        target_type_id: None,
    };
    let fields = Json(vec![
        field("price", "Price", Some("價格")),
        field("colour", "Colour", None),
    ]);
    let products = create!(ContentType::factory() { slug: "products", fields }).await?;
    let data = json!({ "price": "10", "colour": "red" });
    create!(Entry::factory().published() { content_type: &products, slug: "lamp", data: data.clone() }).await?;
    create!(Entry::factory().published() { content_type: &products, slug: "lamp", locale: Locale::ZhTw, data }).await?;

    app.get("/content/products/lamp")
        .await
        .assert_ok()
        .assert_see("Price")
        .assert_dont_see("價格");
    // Without a Chinese label the field keeps its English one
    app.get("/zh-TW/content/products/lamp")
        .await
        .assert_ok()
        .assert_see_in_order(&["價格", "Colour"]);
    Ok(())
}
