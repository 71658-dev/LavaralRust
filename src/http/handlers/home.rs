use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::published_entries::{Alternate, EntryCard};
use crate::models::{ContentType, Entry, FieldKind, Media};
use crate::support::i18n::Locale;

#[laravel::query]
pub struct HomeFilters {
    #[validate(max_length(100))]
    category: Option<String>,
}

/// The newest entry, shown large above the list.
#[derive(Serialize)]
pub struct Featured {
    #[serde(flatten)]
    card: EntryCard,
    cover_url: Option<String>,
}

pub async fn index(Query(filters): Query<HomeFilters>, request: Request) -> laravel::Result<Response> {
    let locale = Locale::current();
    let preferred = Locale::preferred(&request);

    if locale == Locale::DEFAULT && preferred != locale {
        return Ok(Redirect::to(preferred.url("/")).into_response());
    }

    let published = Entry::locale.eq(locale) & Entry::is_published();
    let listed = match &filters.category {
        Some(category) => published.clone() & Entry::data.path("category").eq(category),
        None => published.clone(),
    };

    let entries = Entry::query()
        .filter(listed)
        .with(Entry::content_type)
        .order_by(Entry::published_at.desc())
        .order_by(Entry::id.desc())
        .paginate(10)
        .await?
        .with_query_string()
        .map(|entry| EntryCard::from(&entry));

    let featured = match Entry::query()
        .filter(published)
        .with(Entry::content_type)
        .order_by(Entry::published_at.desc())
        .order_by(Entry::id.desc())
        .first()
        .await?
    {
        Some(entry) => Some(Featured {
            cover_url: cover_url(&entry).await?,
            card: EntryCard::from(&entry),
        }),
        None => None,
    };

    let categories = categories().await?;
    let category = filters.category;
    let alternates = Alternate::all(|other| other.url("/"));

    Ok(view(
        "site.index",
        data! { entries, featured, categories, category, alternates },
    )
    .into_response())
}

/// The choices of every content type's Category field, in the order they were defined.
async fn categories() -> laravel::Result<Vec<String>> {
    let mut categories: Vec<String> = Vec::new();

    for content_type in ContentType::query().order_by(ContentType::id.asc()).get().await? {
        let choices = content_type
            .field_defs()
            .iter()
            .filter(|def| def.key == "category" && def.kind == FieldKind::Select)
            .flat_map(|def| def.options.iter());
        for choice in choices {
            if !categories.contains(choice) {
                categories.push(choice.clone());
            }
        }
    }

    Ok(categories)
}

async fn cover_url(entry: &Entry) -> laravel::Result<Option<String>> {
    let Some(id) = entry.data.get("cover").and_then(|value| value.as_i64()) else {
        return Ok(None);
    };

    match Media::find(id).await? {
        Some(media) if media.is_image() => Ok(Some(media.url().await?)),
        _ => Ok(None),
    }
}
