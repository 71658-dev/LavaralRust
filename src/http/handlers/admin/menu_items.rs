use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;

use crate::models::{AuditLog, ContentType, LinkType, MenuItem, Page, User};
use crate::support::i18n::Locale;

#[laravel::input]
#[validate(authenticated)]
pub struct MenuItemForm {
    #[validate(required, max_length(100))]
    label: String,
    link_type: LinkType,
    page_id: Option<i64>,
    content_type_id: Option<i64>,
    #[validate(max_length(500))]
    url: Option<String>,
    parent_id: Option<i64>,
    /// Only read when the item is created: an item stays in its language's menu.
    locale: Option<Locale>,
}

#[laravel::query]
pub struct MenuFilters {
    locale: Option<Locale>,
}

#[laravel::query]
pub struct NewMenuItem {
    locale: Option<Locale>,
    parent: Option<i64>,
    page: Option<i64>,
}

/// One row of the menu tree in the admin, with what it links to spelled out.
#[derive(Serialize)]
struct MenuRow {
    id: i64,
    label: String,
    link_type: LinkType,
    target: Option<String>,
    href: Option<String>,
    is_first: bool,
    is_last: bool,
    children: Vec<MenuRow>,
}

/// What the form shows before anything is submitted.
#[derive(Serialize)]
struct Defaults {
    parent_id: Option<i64>,
    page_id: Option<i64>,
    label: Option<String>,
    link_type: LinkType,
}

#[derive(Serialize)]
struct Choice {
    id: i64,
    label: String,
}

pub async fn index(Query(filters): Query<MenuFilters>) -> laravel::Result<View> {
    let menu_locale = filters.locale.unwrap_or_else(Locale::current);
    let items = MenuItem::for_locale(menu_locale).await?;

    let top: Vec<&MenuItem> = items.iter().filter(|item| item.parent_id.is_none()).collect();
    let rows: Vec<MenuRow> = top
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let children: Vec<&MenuItem> = items.iter().filter(|child| child.parent_id == Some(item.id)).collect();
            let child_rows = children
                .iter()
                .enumerate()
                .map(|(i, child)| row(child, i == 0, i + 1 == children.len(), Vec::new()))
                .collect();
            row(item, index == 0, index + 1 == top.len(), child_rows)
        })
        .collect();
    let menu_locale = menu_locale.code();

    Ok(view("admin.menu_items.index", data! { rows, menu_locale }))
}

pub async fn create(Query(new): Query<NewMenuItem>) -> laravel::Result<View> {
    let locale = new.locale.unwrap_or_else(Locale::current);
    let page = match new.page {
        Some(id) => Page::find(id).await?,
        None => None,
    };
    let defaults = Defaults {
        parent_id: new.parent,
        page_id: page.as_ref().map(|page| page.id),
        label: page.as_ref().map(|page| page.title.clone()),
        link_type: if page.is_some() { LinkType::Page } else { LinkType::Home },
    };

    form(None, locale, defaults).await
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<MenuItemForm>,
) -> laravel::Result<Redirect> {
    let locale = form.locale.unwrap_or_else(Locale::current);
    let target = Target::check(&form).await?;
    ensure_valid_parent(form.parent_id, locale, None).await?;

    let position = MenuItem::next_position(locale, form.parent_id).await?;
    let item = create!(MenuItem {
        locale,
        parent_id: form.parent_id,
        label: &form.label,
        link_type: form.link_type,
        page_id: target.page_id,
        content_type_id: target.content_type_id,
        url: target.url,
        position,
    })
    .await?;

    AuditLog::record(
        Some(user.id),
        "menu_item.created",
        Some(("menu_item", item.id)),
        None,
        None,
    )
    .await?;
    MenuItem::forget_menus().await?;

    Ok(Redirect::to(menu_url(locale)).with("status", "Menu item added."))
}

pub async fn edit(menu_item: MenuItem) -> laravel::Result<View> {
    let locale = menu_item.locale;
    let defaults = Defaults {
        parent_id: menu_item.parent_id,
        page_id: menu_item.page_id,
        label: Some(menu_item.label.clone()),
        link_type: menu_item.link_type,
    };

    form(Some(menu_item), locale, defaults).await
}

pub async fn update(
    mut menu_item: MenuItem,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<MenuItemForm>,
) -> laravel::Result<Redirect> {
    let target = Target::check(&form).await?;
    ensure_valid_parent(form.parent_id, menu_item.locale, Some(&menu_item)).await?;

    let position = if form.parent_id == menu_item.parent_id {
        menu_item.position
    } else {
        MenuItem::next_position(menu_item.locale, form.parent_id).await?
    };
    update!(menu_item {
        parent_id: form.parent_id,
        label: &form.label,
        link_type: form.link_type,
        page_id: target.page_id,
        content_type_id: target.content_type_id,
        url: target.url,
        position,
    })
    .await?;

    AuditLog::record(
        Some(user.id),
        "menu_item.updated",
        Some(("menu_item", menu_item.id)),
        None,
        None,
    )
    .await?;
    MenuItem::forget_menus().await?;

    Ok(Redirect::to(menu_url(menu_item.locale)).with("status", "Menu item saved."))
}

pub async fn destroy(menu_item: MenuItem, Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let (id, locale) = (menu_item.id, menu_item.locale);
    menu_item.delete().await?;

    AuditLog::record(Some(user.id), "menu_item.deleted", Some(("menu_item", id)), None, None).await?;
    MenuItem::forget_menus().await?;

    Ok(Redirect::to(menu_url(locale)).with("status", "Menu item deleted."))
}

pub fn menu_url(locale: Locale) -> String {
    format!("/admin/menu-items?locale={}", locale.code())
}

async fn form(item: Option<MenuItem>, locale: Locale, defaults: Defaults) -> laravel::Result<View> {
    let has_children = match &item {
        Some(item) => {
            MenuItem::query()
                .filter(MenuItem::parent_id.eq(item.id))
                .exists()
                .await?
        }
        None => false,
    };
    let parents: Vec<Choice> = if has_children {
        Vec::new()
    } else {
        MenuItem::query()
            .filter(MenuItem::locale.eq(locale) & MenuItem::parent_id.eq(None::<i64>))
            .filter(item.as_ref().map(|item| MenuItem::id.ne(item.id)))
            .order_by(MenuItem::position.asc())
            .order_by(MenuItem::id.asc())
            .get()
            .await?
            .into_iter()
            .map(|parent| Choice {
                id: parent.id,
                label: parent.label,
            })
            .collect()
    };
    let pages: Vec<Choice> = Page::query()
        .filter(Page::locale.eq(locale))
        .order_by(Page::title.asc())
        .get()
        .await?
        .into_iter()
        .map(|page| Choice {
            id: page.id,
            label: page.title,
        })
        .collect();
    let content_types = ContentType::query().order_by(ContentType::name.asc()).get().await?;
    let link_types = LinkType::ALL;
    let menu_locale = locale.code();

    Ok(view(
        "admin.menu_items.form",
        data! { item, menu_locale, defaults, has_children, parents, pages, content_types, link_types },
    ))
}

fn row(item: &MenuItem, is_first: bool, is_last: bool, children: Vec<MenuRow>) -> MenuRow {
    let target = match item.link_type {
        LinkType::Home => None,
        LinkType::Page => item.page.as_ref().map(|page| page.title.clone()),
        LinkType::ContentType => item.content_type.as_ref().map(|content_type| content_type.name.clone()),
        LinkType::Url => item.url.clone(),
    };

    MenuRow {
        id: item.id,
        label: item.label.clone(),
        link_type: item.link_type,
        target,
        href: item.href(),
        is_first,
        is_last,
        children,
    }
}

/// The columns a menu item links through, with only the one its link type uses filled in.
#[derive(Default)]
struct Target {
    page_id: Option<i64>,
    content_type_id: Option<i64>,
    url: Option<String>,
}

impl Target {
    async fn check(form: &MenuItemForm) -> laravel::Result<Target> {
        match form.link_type {
            LinkType::Home => Ok(Target::default()),
            LinkType::Page => match form.page_id {
                Some(id) if Page::find(id).await?.is_some() => Ok(Target {
                    page_id: Some(id),
                    ..Target::default()
                }),
                _ => invalid!(page_id => "Choose the page this item links to."),
            },
            LinkType::ContentType => match form.content_type_id {
                Some(id) if ContentType::find(id).await?.is_some() => Ok(Target {
                    content_type_id: Some(id),
                    ..Target::default()
                }),
                _ => invalid!(content_type_id => "Choose the content type this item links to."),
            },
            LinkType::Url => match form.url.as_deref().map(str::trim) {
                Some(url) if is_linkable(url) => Ok(Target {
                    url: Some(url.to_owned()),
                    ..Target::default()
                }),
                _ => {
                    invalid!(url => "Enter a path on this site, such as /content/articles, or a full http(s) address.")
                }
            },
        }
    }
}

/// A path on this site, or an absolute web address. `//host` and `javascript:` are refused...
fn is_linkable(url: &str) -> bool {
    let path = url.starts_with('/') && !url.starts_with("//") && !url.starts_with("/\\");
    let web = ["http://", "https://"]
        .iter()
        .any(|scheme| url.len() > scheme.len() && url[..scheme.len()].eq_ignore_ascii_case(scheme));

    !url.chars().any(char::is_whitespace) && (path || web)
}

/// Menus are two levels deep: a parent must be a top-level item of the same menu, and an item with children of
/// its own stays at the top...
async fn ensure_valid_parent(parent_id: Option<i64>, locale: Locale, item: Option<&MenuItem>) -> laravel::Result<()> {
    let Some(parent_id) = parent_id else {
        return Ok(());
    };

    let parent = MenuItem::find(parent_id).await?;
    let fits = parent.is_some_and(|parent| {
        parent.locale == locale && parent.parent_id.is_none() && item.is_none_or(|item| item.id != parent.id)
    });
    if !fits {
        invalid!(parent_id => "Choose a top-level item of this menu.");
    }

    if let Some(item) = item
        && MenuItem::query()
            .filter(MenuItem::parent_id.eq(item.id))
            .exists()
            .await?
    {
        invalid!(parent_id => "An item with sub-items stays at the top level.");
    }

    Ok(())
}
