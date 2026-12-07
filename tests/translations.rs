use app::models::{ContentType, Entry, EntryStatus, User};
use app::support::i18n::Locale;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn the_admin_follows_the_browser_language_until_one_is_chosen(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin")
        .acting_as(&user)
        .header("accept-language", "zh-TW,zh;q=0.9,en;q=0.8")
        .await
        .assert_ok()
        .assert_see("登出")
        .assert_see_html(r#"<html lang="zh-TW">"#);

    app.put("/locale")
        .acting_as(&user)
        .header("accept-language", "zh-TW")
        .form([("locale", "en"), ("to", "/admin")])
        .await
        .assert_redirect_to("/admin")
        .assert_session_has("locale", "en");

    app.get("/admin")
        .acting_as(&user)
        .header("accept-language", "zh-TW")
        .with_session(json!({ "locale": "en" }))
        .await
        .assert_ok()
        .assert_see("Log out");
    Ok(())
}

#[laravel::test]
async fn the_switcher_only_returns_to_pages_on_this_site(app: Application) {
    for to in [
        "//evil.example/phish",
        "/\\evil.example",
        "/\t/evil.example",
        "/\r\n/evil.example",
        "https://evil.example",
    ] {
        app.put("/locale")
            .form([("locale", "zh-TW"), ("to", to)])
            .await
            .assert_redirect_to("/");
    }

    app.put("/locale")
        .form([("locale", "zh-TW"), ("to", "/content/news?page=2")])
        .await
        .assert_redirect_to("/content/news?page=2");
}

#[laravel::test]
async fn validation_messages_are_translated(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let content_type = ContentType::factory().create().await?;
    let create_url = format!("/admin/content-types/{}/entries/create", content_type.id);

    app.post(format!("/admin/content-types/{}/entries", content_type.id))
        .acting_as(&admin)
        .with_session(json!({ "locale": "zh-TW" }))
        .from(&create_url)
        .form([("title", ""), ("slug", "x"), ("status", "draft")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("「標題」為必填欄位。");
    Ok(())
}

#[laravel::test]
async fn an_entry_can_be_translated_under_the_same_slug(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let content_type = ContentType::factory().create().await?;
    let original = create!(Entry::factory().published() { content_type: &content_type, slug: "hello" }).await?;
    let store_url = format!("/admin/content-types/{}/entries", content_type.id);

    app.get(format!(
        "/admin/content-types/{}/entries/{}/edit",
        content_type.id, original.id
    ))
    .acting_as(&admin)
    .await
    .assert_ok()
    .assert_see(&format!("create?translation_of={}&amp;locale=zh-TW", original.id));

    let translation = [
        ("title", "你好"),
        ("slug", "hello"),
        ("status", "published"),
        ("locale", "zh-TW"),
        ("translation_of", &original.id.to_string()),
    ];
    app.post(&store_url)
        .acting_as(&admin)
        .form(translation)
        .await
        .assert_valid(&[]);
    app.post(&store_url)
        .acting_as(&admin)
        .form(translation)
        .await
        .assert_invalid(&["locale"]);

    let stored = Entry::query()
        .filter(Entry::locale.eq(Locale::ZhTw))
        .first()
        .await?
        .expect("translation was stored");
    assert_eq!(stored.translation_group, original.translation_group);
    assert_eq!(stored.status, EntryStatus::Published);

    let path = format!("/content/{}/hello", content_type.slug);
    app.get(format!("/zh-TW{path}"))
        .await
        .assert_ok()
        .assert_see("你好")
        .assert_see(&path);
    app.get(&path)
        .await
        .assert_ok()
        .assert_see(&original.title)
        .assert_see(&format!("/zh-TW{path}"));
    Ok(())
}

#[laravel::test]
async fn public_listings_only_show_their_own_language(app: Application) -> laravel::Result<()> {
    let content_type = ContentType::factory().create().await?;
    create!(Entry::factory().published() { content_type: &content_type, title: "English only", slug: "english" })
        .await?;
    create!(Entry::factory().published() { content_type: &content_type, title: "只有中文", slug: "chinese", locale: Locale::ZhTw })
        .await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_see("English only")
        .assert_dont_see("只有中文");
    app.get("/zh-TW")
        .await
        .assert_ok()
        .assert_see("只有中文")
        .assert_dont_see("English only")
        .assert_see("最新文章");
    app.get(format!("/zh-TW/content/{}", content_type.slug))
        .await
        .assert_ok()
        .assert_see("只有中文");
    app.get(format!("/content/{}/chinese", content_type.slug))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn the_home_page_sends_readers_to_their_language(app: Application) {
    app.get("/")
        .header("accept-language", "zh-TW,en;q=0.5")
        .await
        .assert_redirect_to("/zh-TW");
    app.get("/")
        .with_session(json!({ "locale": "en" }))
        .header("accept-language", "zh-TW")
        .await
        .assert_ok();
    app.get("/en").await.assert_not_found();
}
