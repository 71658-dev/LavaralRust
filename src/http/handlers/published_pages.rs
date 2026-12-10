use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::published_entries::Alternate;
use crate::models::Page;
use crate::support::i18n::Locale;
use crate::support::markdown;

pub async fn show(Params(slug): Params<String>) -> laravel::Result<View> {
    let locale = Locale::current();
    let page = Page::first_where(Page::locale.eq(locale) & Page::slug.eq(&slug) & Page::is_published())
        .await?
        .or_abort(404)?;

    let translated: Vec<Locale> = Page::query()
        .filter(Page::slug.eq(&slug) & Page::is_published())
        .get()
        .await?
        .into_iter()
        .map(|page| page.locale)
        .collect();
    let alternates = Alternate::all(|other| {
        if translated.contains(&other) {
            other.url(&format!("/pages/{slug}"))
        } else {
            other.url("/")
        }
    });
    let body = markdown::to_safe_html(&page.body);

    Ok(view("site.page", data! { page, body, alternates }))
}
