use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{ContentType, Entry, Page};
use crate::support::i18n::Locale;

/// One address in `sitemap.xml`, relative to the site's root.
#[derive(Serialize)]
struct SitemapUrl {
    path: String,
    updated_at: Option<Timestamp>,
}

/// Every public page in every language, for search engines.
pub async fn show() -> laravel::Result<Response> {
    let mut urls: Vec<SitemapUrl> = Vec::new();
    let content_types = ContentType::query().order_by(ContentType::name.asc()).get().await?;

    for locale in Locale::ALL {
        urls.push(SitemapUrl {
            path: locale.url("/"),
            updated_at: None,
        });
        for content_type in &content_types {
            urls.push(SitemapUrl {
                path: locale.url(&format!("/content/{}", content_type.slug)),
                updated_at: None,
            });
        }
    }

    let pages = Page::query()
        .filter(Page::is_published())
        .order_by(Page::id.asc())
        .get()
        .await?;
    urls.extend(pages.iter().map(|page| SitemapUrl {
        path: page.url(),
        updated_at: Some(page.updated_at),
    }));

    let entries = Entry::query()
        .filter(Entry::is_published())
        .with(Entry::content_type)
        .order_by(Entry::id.asc())
        .get()
        .await?;
    urls.extend(entries.iter().map(|entry| {
        SitemapUrl {
            path: entry
                .locale
                .url(&format!("/content/{}/{}", entry.content_type.slug, entry.slug)),
            updated_at: Some(entry.updated_at),
        }
    }));

    Ok(view("site.sitemap", data! { urls })
        .into_response()
        .with_header("content-type", "application/xml; charset=utf-8"))
}
