use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;

use crate::models::{AuditLog, EntryStatus, MenuItem, Page, User};
use crate::support::i18n::Locale;

#[laravel::input]
#[validate(authenticated)]
pub struct PageForm {
    #[validate(required, max_length(255))]
    title: String,
    #[transform(lowercase)]
    #[validate(required, max_length(200), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z"))]
    slug: String,
    locale: Locale,
    status: EntryStatus,
    #[validate(max_length(200_000))]
    body: Option<String>,
}

#[laravel::query]
pub struct PageFilters {
    locale: Option<Locale>,
}

pub async fn index(Query(filters): Query<PageFilters>) -> laravel::Result<View> {
    let pages = Page::query()
        .filter(filters.locale.map(|locale| Page::locale.eq(locale)))
        .order_by(Page::title.asc())
        .order_by(Page::id.asc())
        .paginate(25)
        .await?
        .with_query_string();
    let locale_filter = filters.locale.map(Locale::code);

    Ok(view("admin.pages.index", data! { pages, locale_filter }))
}

pub async fn create(Query(filters): Query<PageFilters>) -> View {
    let page_locale = filters.locale.unwrap_or_else(Locale::current).code();

    view("admin.pages.form", data! { page => None::<Page>, page_locale })
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PageForm>,
) -> laravel::Result<Redirect> {
    ensure_unique_slug(form.locale, &form.slug, None).await?;

    let published_at = (form.status == EntryStatus::Published).then(|| laravel::now().timestamp());
    let page = create!(Page {
        title: &form.title,
        slug: &form.slug,
        locale: form.locale,
        body: form.body.clone().unwrap_or_default(),
        status: form.status,
        published_at,
    })
    .await?;

    AuditLog::record(Some(user.id), "page.created", Some(("page", page.id)), None, None).await?;
    MenuItem::forget_menus().await?;

    Ok(Redirect::to(format!("/admin/pages/{}/edit", page.id)).with("status", "Page created."))
}

pub async fn edit(page: Page) -> View {
    let page_locale = page.locale.code();

    view("admin.pages.form", data! { page => Some(page), page_locale })
}

pub async fn update(
    mut page: Page,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PageForm>,
) -> laravel::Result<Redirect> {
    ensure_unique_slug(form.locale, &form.slug, Some(page.id)).await?;

    let published_at = match form.status {
        EntryStatus::Published => page.published_at.or_else(|| Some(laravel::now().timestamp())),
        EntryStatus::Draft => None,
    };
    update!(page {
        title: &form.title,
        slug: &form.slug,
        locale: form.locale,
        body: form.body.clone().unwrap_or_default(),
        status: form.status,
        published_at,
    })
    .await?;

    AuditLog::record(Some(user.id), "page.updated", Some(("page", page.id)), None, None).await?;
    MenuItem::forget_menus().await?;

    Ok(Redirect::to(format!("/admin/pages/{}/edit", page.id)).with("status", "Page saved."))
}

pub async fn destroy(page: Page, Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let id = page.id;
    page.delete().await?;

    AuditLog::record(Some(user.id), "page.deleted", Some(("page", id)), None, None).await?;
    MenuItem::forget_menus().await?;

    Ok(Redirect::to("/admin/pages").with("status", "Page deleted."))
}

async fn ensure_unique_slug(locale: Locale, slug: &str, ignore: Option<i64>) -> laravel::Result<()> {
    let taken = Page::query()
        .filter(Page::locale.eq(locale) & Page::slug.eq(slug))
        .filter(ignore.map(|id| Page::id.ne(id)))
        .exists()
        .await?;

    if taken {
        invalid!(slug => "That slug is already used by another page in this language.");
    }

    Ok(())
}
