use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::published_entries::EntryCard;
use crate::models::{ContentType, Entry};

pub async fn show(Params(slug): Params<String>) -> laravel::Result<View> {
    let content_type = ContentType::first_where(ContentType::slug.eq(&slug)).await?.or_abort(404)?;

    let entries = Entry::query()
        .filter(Entry::content_type_id.eq(content_type.id) & Entry::is_published())
        .with(Entry::content_type)
        .order_by(Entry::published_at.desc())
        .order_by(Entry::id.desc())
        .paginate(10)
        .await?
        .map(|entry| EntryCard::from(&entry));

    Ok(view("site.type", data! { content_type, entries }))
}
