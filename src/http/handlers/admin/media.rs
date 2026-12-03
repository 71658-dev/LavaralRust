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
    #[validate(required, image, max_kilobytes(5120))]
    file: UploadedFile,
}

#[derive(Serialize)]
struct MediaRow {
    id: i64,
    url: String,
    original_name: String,
    mime: String,
    size_kb: i64,
    created_at: Timestamp,
    can_delete: bool,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<View> {
    let page = Media::query().order_by(Media::id.desc()).paginate(24).await?;

    let mut rows = Vec::new();
    for media in page.items() {
        rows.push(MediaRow {
            id: media.id,
            url: media.url().await?,
            original_name: media.original_name.clone(),
            mime: media.mime.clone(),
            size_kb: (media.size + 1023) / 1024,
            created_at: media.created_at,
            can_delete: user.can(MediaPolicy::delete, media).await?,
        });
    }
    let media = page.map(|m| m.id);

    Ok(view("admin.media.index", data! { media, rows }))
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Upload>) -> laravel::Result<Redirect> {
    let original_name: String = form.file.client_name().chars().take(200).collect();
    let mime = form.file.content_type().unwrap_or("application/octet-stream").to_string();
    let size = form.file.size() as i64;

    let path = form.file.store("media").disk("public").await?;

    let media = create!(Media {
        path,
        original_name,
        mime,
        size,
        uploaded_by: Some(user.id),
    })
    .await?;

    AuditLog::record(Some(user.id), "media.uploaded", Some(("media", media.id)), None, None).await?;

    Ok(Redirect::back().with("status", "Image uploaded."))
}

pub async fn destroy(media: Media, Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    user.authorize(MediaPolicy::delete, &media).await?;

    laravel::storage::disk("public")?.delete(&media.path).await?;
    let id = media.id;
    media.delete().await?;
    AuditLog::record(Some(user.id), "media.deleted", Some(("media", id)), None, None).await?;

    Ok(Redirect::back().with("status", "Image deleted."))
}
