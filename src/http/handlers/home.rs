use laravel::db;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::http::handlers::published_entries::{Alternate, EntryCard};
use crate::models::{ContentType, Entry, Media};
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
        // Containment, unlike `data->>'category' = …`, can use the `entries_data_gin` index...
        Some(category) => {
            let containing = json!({ "category": category });
            published.clone() & db::raw!("data @> {containing}")
        }
        None => published.clone(),
    };

    let page = Entry::query()
        .filter(listed)
        .with(Entry::content_type)
        .order_by(Entry::published_at.desc())
        .order_by(Entry::id.desc())
        .paginate(10)
        .await?
        .with_query_string();

    // The first page of the unfiltered list already starts with the newest entry.
    let lists_newest = filters.category.is_none() && page.current_page() == 1;
    let newest = if lists_newest {
        None
    } else {
        Entry::query()
            .filter(published)
            .with(Entry::content_type)
            .order_by(Entry::published_at.desc())
            .order_by(Entry::id.desc())
            .first()
            .await?
    };
    let featured_entry = if lists_newest {
        page.items().first()
    } else {
        newest.as_ref()
    };
    let featured = match featured_entry {
        Some(entry) => Some(Featured {
            cover_url: cover_url(entry).await?,
            card: EntryCard::from(entry),
        }),
        None => None,
    };
    let entries = page.map(|entry| EntryCard::from(&entry));

    let categories = ContentType::categories().await?;
    let category = filters.category;
    let alternates = Alternate::all(|other| other.url("/"));
    let elsewhere = match featured {
        Some(_) => Vec::new(),
        None => languages_with_content(locale).await?,
    };

    Ok(view(
        "site.index",
        data! { entries, featured, categories, category, alternates, elsewhere },
    )
    .into_response())
}

/// The other languages that have something published, offered to readers of an empty one.
async fn languages_with_content(locale: Locale) -> laravel::Result<Vec<Alternate>> {
    let mut languages = Vec::new();

    for other in Locale::ALL.into_iter().filter(|other| *other != locale) {
        let published = Entry::locale.eq(other) & Entry::is_published();
        if Entry::query().filter(published).exists().await? {
            languages.push(Alternate {
                code: other.code(),
                label: other.label(),
                url: other.url("/"),
            });
        }
    }

    Ok(languages)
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
