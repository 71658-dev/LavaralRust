use laravel::http::UploadedFile;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::view::View;
use serde::Serialize;

use crate::models::{AuditLog, Media, MediaPolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(
        required,
        max_items(10),
        each(
            // Checked against each file's contents. Formats a browser would run on this site, such as
            // HTML or SVG, are deliberately missing...
            mimes(
                "jpg", "png", "gif", "webp", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp",
                "rtf", "epub", "zip", "7z", "rar", "gz", "tar", "mp3", "m4a", "ogg", "opus", "wav", "flac", "aac",
                "mp4", "m4v", "webm", "mov"
            )
            .message("File :position isn't a supported file type."),
            max_kilobytes(20480).message("File :position is larger than 20 MB.")
        )
    )]
    files: Vec<UploadedFile>,
}

#[laravel::query]
pub struct MediaFilters {
    #[validate(max_length(200))]
    search: Option<String>,
}

#[derive(Serialize)]
struct MediaRow {
    id: i64,
    url: String,
    original_name: String,
    mime: String,
    kind: &'static str,
    is_image: bool,
    size_kb: i64,
    created_at: Timestamp,
    can_delete: bool,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<MediaFilters>,
) -> laravel::Result<View> {
    let page = Media::query()
        .filter(
            filters
                .search
                .as_deref()
                .map(|search| Media::original_name.contains(search)),
        )
        .order_by(Media::id.desc())
        .paginate(24)
        .await?
        .with_query_string();
    let library_is_empty = filters.search.is_none() && page.items().is_empty();

    let mut rows = Vec::new();
    for media in page.items() {
        rows.push(MediaRow {
            id: media.id,
            url: media.url().await?,
            original_name: media.original_name.clone(),
            mime: media.mime.clone(),
            kind: media.kind(),
            is_image: media.is_image(),
            size_kb: (media.size + 1023) / 1024,
            created_at: media.created_at,
            can_delete: user.can(MediaPolicy::delete, media).await?,
        });
    }
    let media = page.map(|m| m.id);

    let search = filters.search;

    Ok(view(
        "admin.media.index",
        data! { media, rows, search, library_is_empty },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Upload>) -> laravel::Result<Redirect> {
    let count = form.files.len();

    for file in &form.files {
        let original_name: String = file.client_name().chars().take(200).collect();
        let mime = file.content_type().unwrap_or("application/octet-stream").to_string();
        let size = file.size() as i64;

        let path = file.store("media").disk("public").await?;

        let media = create!(Media {
            path,
            original_name,
            mime,
            size,
            uploaded_by: Some(user.id),
        })
        .await?;

        AuditLog::record(Some(user.id), "media.uploaded", Some(("media", media.id)), None, None).await?;
    }

    let status = if count == 1 {
        "File uploaded.".to_owned()
    } else {
        format!("{count} files uploaded.")
    };
    Ok(Redirect::back().with("status", status))
}

pub async fn destroy(media: Media, Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    user.authorize(MediaPolicy::delete, &media).await?;

    laravel::storage::disk("public")?.delete(&media.path).await?;
    let id = media.id;
    media.delete().await?;
    AuditLog::record(Some(user.id), "media.deleted", Some(("media", id)), None, None).await?;

    Ok(Redirect::back().with("status", "Image deleted."))
}
