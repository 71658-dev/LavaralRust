use app::models::{ContentType, LinkType, MenuItem, Page, User};
use app::support::i18n::Locale;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn authors_cannot_change_the_site_map(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;

    app.get("/admin/pages").acting_as(&author).await.assert_forbidden();
    app.get("/admin/menu-items").acting_as(&author).await.assert_forbidden();
    app.post("/admin/pages")
        .acting_as(&author)
        .form([
            ("title", "About"),
            ("slug", "about"),
            ("locale", "en"),
            ("status", "published"),
        ])
        .await
        .assert_forbidden();
    app.get("/admin").acting_as(&author).await.assert_dont_see("Site map");
    Ok(())
}

#[laravel::test]
async fn an_editor_publishes_a_page(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .form([
            ("title", "About us"),
            ("slug", "about"),
            ("locale", "en"),
            ("status", "published"),
            ("body", "We **make** things."),
        ])
        .await
        .assert_valid(&[])
        .assert_redirect();
    app.assert_database_has("audit_logs", json!({ "user_id": editor.id, "action": "page.created" }))
        .await;

    app.get("/pages/about")
        .await
        .assert_ok()
        .assert_see("About us")
        .assert_see_html("<strong>make</strong>");
    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/xml")
        .assert_see("/pages/about</loc>");
    Ok(())
}

#[laravel::test]
async fn draft_pages_stay_off_the_site(app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory() { slug: "secret" }).await?;
    create!(MenuItem::factory() {
        label: "Secret",
        link_type: LinkType::Page,
        page_id: Some(page.id),
        url: None::<String>,
    })
    .await?;

    app.get("/pages/secret").await.assert_not_found();
    app.get("/").await.assert_ok().assert_dont_see("Secret");
    app.get("/sitemap.xml").await.assert_dont_see("/pages/secret");
    Ok(())
}

#[laravel::test]
async fn a_page_slug_is_unique_within_its_language(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    create!(Page::factory() { slug: "about" }).await?;

    let page = |locale| {
        [
            ("title", "About"),
            ("slug", "about"),
            ("locale", locale),
            ("status", "draft"),
        ]
    };
    app.post("/admin/pages")
        .acting_as(&editor)
        .form(page("en"))
        .await
        .assert_invalid(&["slug"]);
    app.post("/admin/pages")
        .acting_as(&editor)
        .form(page("zh-TW"))
        .await
        .assert_valid(&[]);
    Ok(())
}

#[laravel::test]
async fn a_translated_page_switches_language_in_place(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { slug: "about", title: "About" }).await?;
    create!(Page::factory().published() { slug: "about", title: "關於我們", locale: Locale::ZhTw }).await?;

    app.get("/zh-TW/pages/about")
        .await
        .assert_ok()
        .assert_see("關於我們")
        .assert_see_html(r#"name="to" value="/pages/about""#);
    Ok(())
}

#[laravel::test]
async fn deleting_a_page_drops_it_from_the_menu(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let page = create!(Page::factory().published() { slug: "about" }).await?;
    app.post("/admin/menu-items")
        .acting_as(&editor)
        .form([
            ("label", "About us"),
            ("link_type", "page"),
            ("page_id", &page.id.to_string()),
            ("locale", "en"),
        ])
        .await
        .assert_valid(&[]);
    app.get("/").await.assert_see_html(r#"href="/pages/about""#);

    app.delete(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect_to("/admin/pages");

    app.get("/").await.assert_dont_see("About us").assert_see("Latest");
    app.get("/admin/menu-items?locale=en")
        .acting_as(&editor)
        .await
        .assert_see("Not shown: the page is a draft or was deleted.");
    Ok(())
}

#[laravel::test]
async fn the_menu_replaces_the_default_link_and_nests_one_level(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let articles = create!(ContentType::factory() { name: "Articles", slug: "articles" }).await?;

    app.get("/").await.assert_see("Latest");

    app.post("/admin/menu-items")
        .acting_as(&editor)
        .form([
            ("label", "Read"),
            ("link_type", "content_type"),
            ("content_type_id", &articles.id.to_string()),
            ("locale", "en"),
        ])
        .await
        .assert_valid(&[]);
    let parent = MenuItem::first_where(MenuItem::label.eq("Read")).await?.unwrap();
    app.post("/admin/menu-items")
        .acting_as(&editor)
        .form([
            ("label", "Hello post"),
            ("link_type", "url"),
            ("url", "/content/articles/hello"),
            ("parent_id", &parent.id.to_string()),
            ("locale", "en"),
        ])
        .await
        .assert_valid(&[]);
    let child = MenuItem::first_where(MenuItem::label.eq("Hello post")).await?.unwrap();

    app.get("/")
        .await
        .assert_dont_see("Latest")
        .assert_see_html(r#"href="/content/articles""#)
        .assert_see_html(r#"href="/content/articles/hello""#)
        .assert_see_in_order(&["Read", "Hello post"]);
    app.get("/zh-TW").await.assert_dont_see("Hello post");

    app.post("/admin/menu-items")
        .acting_as(&editor)
        .form([
            ("label", "Too deep"),
            ("link_type", "home"),
            ("parent_id", &child.id.to_string()),
            ("locale", "en"),
        ])
        .await
        .assert_invalid(&["parent_id"]);
    app.put(format!("/admin/menu-items/{}", parent.id))
        .acting_as(&editor)
        .form([
            ("label", "Read"),
            ("link_type", "home"),
            ("parent_id", &child.id.to_string()),
        ])
        .await
        .assert_invalid(&["parent_id"]);
    Ok(())
}

#[laravel::test]
async fn menu_links_must_be_on_the_web(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;

    for url in ["javascript:alert(1)", "//evil.example", "evil.example", "https://"] {
        app.post("/admin/menu-items")
            .acting_as(&editor)
            .form([("label", "Bad"), ("link_type", "url"), ("url", url), ("locale", "en")])
            .await
            .assert_invalid(&["url"]);
    }
    app.post("/admin/menu-items")
        .acting_as(&editor)
        .form([
            ("label", "Docs"),
            ("link_type", "url"),
            ("url", "https://example.com/docs"),
            ("locale", "en"),
        ])
        .await
        .assert_valid(&[]);
    app.post("/admin/menu-items")
        .acting_as(&editor)
        .form([
            ("label", "Lost"),
            ("link_type", "page"),
            ("page_id", ""),
            ("locale", "en"),
        ])
        .await
        .assert_invalid(&["page_id"]);
    Ok(())
}

#[laravel::test]
async fn menu_items_move_up_and_down(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    for label in ["First", "Second", "Third"] {
        app.post("/admin/menu-items")
            .acting_as(&editor)
            .form([("label", label), ("link_type", "home"), ("locale", "en")])
            .await
            .assert_valid(&[]);
    }
    let third = MenuItem::first_where(MenuItem::label.eq("Third")).await?.unwrap();

    app.get("/").await.assert_see_in_order(&["First", "Second", "Third"]);

    app.put(format!("/admin/menu-items/{}/position", third.id))
        .acting_as(&editor)
        .form([("direction", "up")])
        .await
        .assert_redirect_to("/admin/menu-items?locale=en");
    app.get("/").await.assert_see_in_order(&["First", "Third", "Second"]);

    let first = MenuItem::first_where(MenuItem::label.eq("First")).await?.unwrap();
    app.put(format!("/admin/menu-items/{}/position", first.id))
        .acting_as(&editor)
        .form([("direction", "up")])
        .await
        .assert_redirect();
    app.get("/").await.assert_see_in_order(&["First", "Third", "Second"]);
    Ok(())
}

#[laravel::test]
async fn deleting_a_menu_item_removes_its_sub_items(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().create().await?;
    let parent = create!(MenuItem::factory() { label: "Parent" }).await?;
    create!(MenuItem::factory() { label: "Child", parent_id: Some(parent.id) }).await?;

    app.delete(format!("/admin/menu-items/{}", parent.id))
        .acting_as(&editor)
        .await
        .assert_redirect_to("/admin/menu-items?locale=en");

    app.assert_database_count("menu_items", 0).await;
    Ok(())
}

#[laravel::test]
async fn the_site_map_screens_render_in_both_languages(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let page = create!(Page::factory() { title: "Contact" }).await?;
    let item = create!(MenuItem::factory() { label: "Home" }).await?;

    for (locale, heading) in [("en", "Site map"), ("zh-TW", "網站地圖")] {
        let session = json!({ "locale": locale });
        app.get("/admin/menu-items")
            .acting_as(&admin)
            .with_session(session.clone())
            .await
            .assert_ok()
            .assert_see(heading);
        app.get("/admin/menu-items/create")
            .acting_as(&admin)
            .with_session(session.clone())
            .await
            .assert_ok();
        app.get(format!("/admin/menu-items/{}/edit", item.id))
            .acting_as(&admin)
            .with_session(session.clone())
            .await
            .assert_ok();
        app.get("/admin/pages")
            .acting_as(&admin)
            .with_session(session.clone())
            .await
            .assert_ok()
            .assert_see("Contact");
        app.get("/admin/pages/create")
            .acting_as(&admin)
            .with_session(session.clone())
            .await
            .assert_ok();
        app.get(format!("/admin/pages/{}/edit", page.id))
            .acting_as(&admin)
            .with_session(session)
            .await
            .assert_ok();
    }
    Ok(())
}
