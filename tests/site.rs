use app::models::{ContentType, Entry, FieldDef, FieldKind};
use app::support::i18n::Locale;
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::json;

async fn articles() -> laravel::Result<ContentType> {
    let field = |key: &str, kind, options: &[&str]| FieldDef {
        key: key.into(),
        label: key.into(),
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
        .assert_see("Nothing has been published yet.");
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
