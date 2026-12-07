use app::models::{ContentType, FieldDef, FieldKind, Media, User};
use laravel::db::Json;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

#[laravel::test]
async fn images_are_stored_under_a_random_name(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .attach("files[]", Attachment::fake_image("../../evil name.png", 40, 40))
        .await
        .assert_valid(&[])
        .assert_redirect();

    let media = Media::query().first().await?.expect("media row was created");
    assert!(media.path.starts_with("media/"));
    assert!(!media.path.contains("evil"));
    disk.assert_exists(&media.path).await;

    app.get("/admin/media")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("evil name.png")
        .assert_see_html(r#"data-lightbox-open data-name="evil name.png""#);
    Ok(())
}

#[laravel::test]
async fn non_images_are_rejected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .attach("files[]", Attachment::fake_image("fine.png", 10, 10))
        .attach(
            "files[]",
            Attachment::from_data(b"<svg onload=alert(1)></svg>".to_vec(), "x.svg"),
        )
        .await
        .assert_invalid(&["files.1"]);

    app.assert_database_count("media", 0).await;
    Ok(())
}

#[laravel::test]
async fn several_images_upload_in_one_request(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .attach("files[]", Attachment::fake_image("one.png", 20, 20))
        .attach("files[]", Attachment::fake_image("two.png", 20, 20))
        .attach("files[]", Attachment::fake_image("three.png", 20, 20))
        .await
        .assert_valid(&[])
        .assert_session_has("status", "3 files uploaded.");

    app.assert_database_count("media", 3).await;
    Ok(())
}

#[laravel::test]
async fn rejected_files_are_named_by_position_in_the_readers_language(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .with_session(json!({ "locale": "zh-TW" }))
        .from("/admin/media")
        .attach("files[]", Attachment::fake_image("fine.png", 10, 10))
        .attach("files[]", Attachment::from_data(b"plain text".to_vec(), "notes.png"))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("第 2 個檔案不是支援的檔案類型。");
    Ok(())
}

#[laravel::test]
async fn the_library_can_be_searched_by_file_name(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .attach("files[]", Attachment::fake_image("harbour-sunset.png", 20, 20))
        .attach("files[]", Attachment::fake_image("team-photo.png", 20, 20))
        .await
        .assert_valid(&[]);

    app.get("/admin/media?search=SUNSET")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("harbour-sunset.png")
        .assert_dont_see("team-photo.png");
    app.get("/admin/media?search=nothing")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("No files match");
    Ok(())
}

#[laravel::test]
async fn documents_upload_and_show_their_type_icon(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .attach(
            "files[]",
            Attachment::from_data(b"%PDF-1.4\n%fake\n".to_vec(), "Annual report.pdf"),
        )
        .await
        .assert_valid(&[]);

    let media = Media::query().first().await?.expect("the PDF was stored");
    assert_eq!(media.mime, "application/pdf");
    assert!(media.path.ends_with(".pdf"));

    app.get("/admin/media")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("Annual report.pdf")
        .assert_see_html(r#"data-kind="pdf""#);
    Ok(())
}

#[laravel::test]
async fn files_a_browser_would_run_are_rejected(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;

    app.post("/admin/media")
        .acting_as(&user)
        .attach(
            "files[]",
            Attachment::from_data(b"<html><script>alert(1)</script></html>".to_vec(), "page.pdf"),
        )
        .await
        .assert_invalid(&["files.0"]);

    app.assert_database_count("media", 0).await;
    Ok(())
}

#[laravel::test]
async fn image_fields_only_accept_images(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let admin = User::factory().admin().create().await?;
    let cover = FieldDef {
        key: "cover".into(),
        label: "Cover".into(),
        kind: FieldKind::Media,
        required: false,
        help: None,
        options: vec![],
        max_length: None,
        target_type_id: None,
    };
    let content_type = create!(ContentType::factory() { fields: Json(vec![cover]) }).await?;

    app.post("/admin/media")
        .acting_as(&admin)
        .attach(
            "files[]",
            Attachment::from_data(b"%PDF-1.4\n%fake\n".to_vec(), "report.pdf"),
        )
        .attach("files[]", Attachment::fake_image("photo.png", 10, 10))
        .await
        .assert_valid(&[]);
    let pdf = Media::query()
        .filter(Media::mime.eq("application/pdf"))
        .first()
        .await?
        .expect("pdf stored");
    let photo = Media::query()
        .filter(Media::mime.eq("image/png"))
        .first()
        .await?
        .expect("image stored");

    let entries = format!("/admin/content-types/{}/entries", content_type.id);
    app.get(format!("{entries}/create"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("photo.png")
        .assert_dont_see("report.pdf");
    let pdf_id = pdf.id.to_string();
    let entry = [
        ("title", "With a PDF"),
        ("slug", "with-pdf"),
        ("status", "draft"),
        ("fields[cover]", pdf_id.as_str()),
    ];
    app.post(&entries)
        .acting_as(&admin)
        .form(entry)
        .await
        .assert_invalid(&["fields.cover"]);
    let photo_id = photo.id.to_string();
    let entry = [
        ("title", "With a photo"),
        ("slug", "with-photo"),
        ("status", "draft"),
        ("fields[cover]", photo_id.as_str()),
    ];
    app.post(&entries).acting_as(&admin).form(entry).await.assert_valid(&[]);
    Ok(())
}

#[laravel::test]
async fn audio_and_video_can_be_played_from_the_library(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let mp3 = [b"ID3\x03\x00\x00\x00\x00\x00\x0f".as_slice(), &[0u8; 64]].concat();
    let mp4 = [
        b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00mp42isom".as_slice(),
        &[0u8; 64],
    ]
    .concat();

    app.post("/admin/media")
        .acting_as(&user)
        .attach("files[]", Attachment::from_data(mp3, "theme.mp3"))
        .attach("files[]", Attachment::from_data(mp4, "trailer.mp4"))
        .await
        .assert_valid(&[]);

    app.get("/admin/media")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see_html(r#"data-play="audio" data-name="theme.mp3""#)
        .assert_see_html(r#"data-play="video" data-name="trailer.mp4""#)
        .assert_see("Play theme.mp3");
    Ok(())
}

#[laravel::test]
async fn uploads_are_capped_per_minute_and_per_hour(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let user = User::factory().create().await?;
    let upload = || {
        app.post("/admin/media")
            .acting_as(&user)
            .attach("files[]", Attachment::fake_image("photo.png", 4, 4))
    };
    app.freeze_time();

    for minute in 0..3 {
        if minute > 0 {
            app.travel(1.minutes());
        }
        for _ in 0..10 {
            upload().await.assert_redirect();
        }
        upload().await.assert_too_many_requests();
    }

    // A minute later the per-minute limit has room for a full batch again, but the hourly cap doesn't.
    app.travel(1.minutes());
    let mut accepted = 0;
    for _ in 0..10 {
        if upload().await.status().is_redirection() {
            accepted += 1;
        }
    }
    assert!(accepted < 10, "the hourly cap let a fourth full batch through");
    Ok(())
}
