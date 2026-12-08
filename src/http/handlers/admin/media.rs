use std::collections::HashMap;

use laravel::db::{self, Condition, col};
use laravel::http::UploadedFile;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use serde::{Deserialize, Serialize};
use serde_json::json;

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

/// The sidebar's places: the whole library, recent uploads, or one family of files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Shelf {
    #[default]
    All,
    Recent,
    Images,
    Videos,
    Audio,
    Other,
}

impl Shelf {
    const LIBRARY: [Shelf; 2] = [Shelf::All, Shelf::Recent];
    const KINDS: [Shelf; 4] = [Shelf::Images, Shelf::Videos, Shelf::Audio, Shelf::Other];

    /// How many files every shelf holds, in [`Shelf::LIBRARY`] then [`Shelf::KINDS`] order, counted in one
    /// round trip: the whole library outside, each other shelf in a subquery.
    async fn counts() -> laravel::Result<[u64; 6]> {
        let shelves = Shelf::LIBRARY.into_iter().chain(Shelf::KINDS).skip(1);
        let subqueries: Vec<_> = shelves
            .map(|shelf| {
                db::table("media")
                    .select([col("*").count()])
                    .filter(shelf.condition())
                    .alias(shelf.key())
            })
            .collect();

        let counts: (i64, i64, i64, i64, i64, i64) = db::table("media")
            .select([col("*").count().alias("all")])
            .add_select(&subqueries)
            .first()
            .await?
            .unwrap_or_default();

        Ok([counts.0, counts.1, counts.2, counts.3, counts.4, counts.5].map(|count| count as u64))
    }

    fn condition(self) -> Option<Condition> {
        let image = || Media::mime.starts_with("image/");
        let video = || Media::mime.starts_with("video/");
        let audio = || Media::mime.starts_with("audio/");

        match self {
            Shelf::All => None,
            Shelf::Recent => Some(Media::created_at.gt(laravel::now().minus(7.days()))),
            Shelf::Images => Some(image()),
            Shelf::Videos => Some(video()),
            Shelf::Audio => Some(audio()),
            Shelf::Other => Some(!(image() | video() | audio())),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Shelf::All => "All media",
            Shelf::Recent => "Recent",
            Shelf::Images => "Images",
            Shelf::Videos => "Videos",
            Shelf::Audio => "Audio",
            Shelf::Other => "Other files",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Shelf::All => "all",
            Shelf::Recent => "recent",
            Shelf::Images => "images",
            Shelf::Videos => "videos",
            Shelf::Audio => "audio",
            Shelf::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    #[default]
    Date,
    Name,
    Size,
    Kind,
}

#[laravel::query]
pub struct MediaFilters {
    #[validate(max_length(200))]
    search: Option<String>,
    #[default]
    show: Shelf,
    #[default]
    sort: Sort,
}

#[derive(Serialize)]
struct ShelfLink {
    key: &'static str,
    title: &'static str,
    count: u64,
    current: bool,
}

#[derive(Serialize)]
struct MediaRow {
    id: i64,
    url: String,
    original_name: String,
    mime: String,
    kind: &'static str,
    is_image: bool,
    size: String,
    created_at: Timestamp,
    uploaded_by: Option<String>,
    can_delete: bool,
}

/// The library page, or one page of files as JSON for the editor's file picker.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<MediaFilters>,
    request: Request,
) -> laravel::Result<Response> {
    let search = || {
        filters
            .search
            .as_deref()
            .map(|search| Media::original_name.contains(search))
    };
    let order = match filters.sort {
        Sort::Date => Media::id.desc(),
        Sort::Name => Media::original_name.asc(),
        Sort::Size => Media::size.desc(),
        Sort::Kind => Media::mime.asc(),
    };
    let page = Media::query()
        .filter(filters.show.condition())
        .filter(search())
        .order_by(order)
        .order_by(Media::id.desc())
        .paginate(48)
        .await?
        .with_query_string();
    let total_size: Option<i64> = Media::query()
        .filter(filters.show.condition())
        .filter(search())
        .sum(Media::size)
        .await?;

    let counts = Shelf::counts().await?;
    let link = |(shelf, count): (Shelf, &u64)| ShelfLink {
        key: shelf.key(),
        title: shelf.title(),
        count: *count,
        current: shelf == filters.show,
    };
    let library: Vec<ShelfLink> = Shelf::LIBRARY.into_iter().zip(&counts[..2]).map(link).collect();
    let kinds: Vec<ShelfLink> = Shelf::KINDS.into_iter().zip(&counts[2..]).map(link).collect();
    let library_is_empty = library[0].count == 0;

    let uploader_ids: Vec<i64> = page.items().iter().filter_map(|m| m.uploaded_by).collect();
    let uploaders: HashMap<i64, String> = User::query()
        .filter(User::id.is_in(uploader_ids))
        .get()
        .await?
        .into_iter()
        .map(|u| (u.id, u.name))
        .collect();

    let mut rows = Vec::new();
    for media in page.items() {
        rows.push(MediaRow {
            id: media.id,
            url: media.url().await?,
            original_name: media.original_name.clone(),
            mime: media.mime.clone(),
            kind: media.kind(),
            is_image: media.is_image(),
            size: human_size(media.size),
            created_at: media.created_at,
            uploaded_by: media.uploaded_by.and_then(|id| uploaders.get(&id).cloned()),
            can_delete: user.can(MediaPolicy::delete, media).await?,
        });
    }
    if request.wants_json() {
        return Ok(Json(json!({ "data": rows, "has_more": page.current_page() < page.last_page() })).into_response());
    }

    let total = page.total();
    let media = page.map(|m| m.id);
    let total_size = human_size(total_size.unwrap_or(0));
    let shelf = json!({ "key": filters.show.key(), "title": filters.show.title() });
    let (sort, search) = (filters.sort, filters.search);

    Ok(view(
        "admin.media.index",
        data! { media, rows, total, total_size, library, kinds, shelf, sort, search, library_is_empty },
    )
    .into_response())
}

fn human_size(bytes: i64) -> String {
    if bytes < 1024 * 1024 {
        format!("{} KB", (bytes + 1023) / 1024)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[derive(Serialize)]
struct Uploaded {
    id: i64,
    url: String,
    original_name: String,
    kind: &'static str,
}

/// Stores the uploaded files. The editor uploads with `fetch` and gets the new files back as JSON.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    upload: ValidRequest<Upload>,
) -> laravel::Result<Response> {
    let (form, request) = upload.into_parts();
    let count = form.files.len();
    let mut uploaded = Vec::new();

    let stored = store_files(&form.files, &user, &mut uploaded).await;
    // Logged in one insert, and before any error is returned, so the files that did get stored are on record.
    let ids: Vec<i64> = uploaded.iter().map(|file| file.id).collect();
    AuditLog::record_each(user.id, "media.uploaded", "media", &ids).await?;
    stored?;

    if request.wants_json() {
        return Ok(Json(json!({ "data": uploaded })).into_response());
    }

    let status = if count == 1 {
        "File uploaded.".to_owned()
    } else {
        format!("{count} files uploaded.")
    };
    Ok(Redirect::back().with("status", status).into_response())
}

async fn store_files(files: &[UploadedFile], user: &User, uploaded: &mut Vec<Uploaded>) -> laravel::Result<()> {
    for file in files {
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

        uploaded.push(Uploaded {
            id: media.id,
            url: media.url().await?,
            kind: media.kind(),
            original_name: media.original_name,
        });
    }

    Ok(())
}

pub async fn destroy(media: Media, Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    user.authorize(MediaPolicy::delete, &media).await?;

    laravel::storage::disk("public")?.delete(&media.path).await?;
    let id = media.id;
    media.delete().await?;
    AuditLog::record(Some(user.id), "media.deleted", Some(("media", id)), None, None).await?;

    Ok(Redirect::back().with("status", "Image deleted."))
}
