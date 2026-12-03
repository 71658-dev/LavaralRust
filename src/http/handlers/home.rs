use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::published_entries::EntryCard;
use crate::models::Entry;

pub async fn index() -> laravel::Result<View> {
    let entries = Entry::query()
        .filter(Entry::is_published())
        .with(Entry::content_type)
        .order_by(Entry::published_at.desc())
        .order_by(Entry::id.desc())
        .paginate(10)
        .await?
        .map(|entry| EntryCard::from(&entry));

    Ok(view("site.index", data! { entries }))
}
