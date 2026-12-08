use laravel::db::{Json, seeder};
use laravel::model::create;
use serde_json::json;

use crate::models::{ContentType, Entry, EntryStatus, FieldDef, FieldKind};

/// Creates a demo "Article" content type with two entries. Admin accounts come from `cms:create-admin`...
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    if ContentType::query()
        .filter(ContentType::slug.eq("articles"))
        .exists()
        .await?
    {
        return Ok(());
    }

    let fields = Json(vec![
        field("summary", "Summary", "摘要", FieldKind::Textarea, false),
        field("body", "Body", "內文", FieldKind::RichText, true),
        field("cover", "Cover image", "封面圖片", FieldKind::Media, false),
        field("published_on", "Published on", "發布日期", FieldKind::Date, false),
        FieldDef {
            options: vec!["News".into(), "Guide".into(), "Opinion".into()],
            ..field("category", "Category", "分類", FieldKind::Select, false)
        },
    ]);

    let articles = create!(ContentType {
        name: "Article",
        slug: "articles",
        description: Some("Blog-style articles written in Markdown."),
        fields,
    })
    .await?;

    let entries = [
        (
            "Hello, Rust CMS",
            "hello-rust-cms",
            json!({
                "summary": "A first article, created by the seeder.",
                "body": "## Welcome\n\nThis CMS runs on **Laravel for Rust**. Content types and their fields are defined in the admin area.",
                "published_on": "2026-12-03",
                "category": "News",
            }),
        ),
        (
            "Defining your own content types",
            "defining-content-types",
            json!({
                "summary": "How custom fields work.",
                "body": "Go to **Admin → Content types**, add fields such as *Number*, *Date* or *Choice list*, and start writing entries.\n\n- Values are stored as JSONB\n- Each field is validated on save",
                "category": "Guide",
            }),
        ),
    ];

    for (title, slug, data) in entries {
        create!(Entry {
            content_type: &articles,
            title,
            slug,
            status: EntryStatus::Published,
            data,
            author_id: None::<i64>,
            published_at: laravel::now(),
        })
        .await?;
    }

    Ok(())
}

fn field(key: &str, label: &str, label_zh_tw: &str, kind: FieldKind, required: bool) -> FieldDef {
    FieldDef {
        key: key.into(),
        label: label.into(),
        label_zh_tw: Some(label_zh_tw.into()),
        kind,
        required,
        help: None,
        options: vec![],
        max_length: None,
        target_type_id: None,
    }
}
