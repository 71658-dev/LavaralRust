use laravel::cache;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use super::{ContentType, EntryStatus, Page};
use crate::support::i18n::Locale;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LinkType {
    Home,
    Page,
    ContentType,
    Url,
}

impl LinkType {
    pub const ALL: [LinkType; 4] = [LinkType::Home, LinkType::Page, LinkType::ContentType, LinkType::Url];
}

/// One link in a language's main menu. Top-level items may hold one level of children, shown as a dropdown.
#[model]
pub struct MenuItem {
    pub id: i64,
    #[default]
    pub locale: Locale,
    pub parent_id: Option<i64>,
    pub label: String,
    pub link_type: LinkType,
    pub page_id: Option<i64>,
    pub content_type_id: Option<i64>,
    pub url: Option<String>,
    #[default]
    pub position: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub page: BelongsTo<Option<Page>>,
    #[belongs_to]
    pub content_type: BelongsTo<Option<ContentType>>,
}

/// A menu link as the public site draws it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MenuLink {
    pub label: String,
    pub url: String,
    pub children: Vec<MenuLink>,
}

impl MenuItem {
    /// Every item of `locale`'s menu with its page and content type loaded, parents before their children.
    pub async fn for_locale(locale: Locale) -> laravel::Result<Vec<MenuItem>> {
        MenuItem::query()
            .filter(MenuItem::locale.eq(locale))
            .with(MenuItem::page)
            .with(MenuItem::content_type)
            .order_by(MenuItem::position.asc())
            .order_by(MenuItem::id.asc())
            .get()
            .await
    }

    /// The public site's menu for `locale`. Links whose page or content type is gone, or whose page isn't
    /// published, are left out. Cached until [`MenuItem::forget_menus`] runs after a change...
    pub async fn menu(locale: Locale) -> laravel::Result<Vec<MenuLink>> {
        cache::remember(&format!("menu:{}", locale.code()), 1.day(), async || {
            let items = MenuItem::for_locale(locale).await?;
            let link = |item: &MenuItem, children| {
                item.href().map(|url| MenuLink {
                    label: item.label.clone(),
                    url,
                    children,
                })
            };

            Ok(items
                .iter()
                .filter(|item| item.parent_id.is_none())
                .filter_map(|parent| {
                    let children = items
                        .iter()
                        .filter(|child| child.parent_id == Some(parent.id))
                        .filter_map(|child| link(child, Vec::new()))
                        .collect();
                    link(parent, children)
                })
                .collect::<Vec<_>>())
        })
        .await
    }

    pub async fn forget_menus() -> laravel::Result<()> {
        for locale in Locale::ALL {
            cache::forget(&format!("menu:{}", locale.code())).await?;
        }

        Ok(())
    }

    /// Where the item leads, if its target still exists. Needs `page` and `content_type` loaded.
    pub fn href(&self) -> Option<String> {
        match self.link_type {
            LinkType::Home => Some(self.locale.url("/")),
            LinkType::Page => self
                .page
                .as_ref()
                .filter(|page| page.status == EntryStatus::Published)
                .map(Page::url),
            LinkType::ContentType => self
                .content_type
                .as_ref()
                .map(|content_type| self.locale.url(&format!("/content/{}", content_type.slug))),
            LinkType::Url => self.url.clone(),
        }
    }

    /// The position after the last of the items sharing `parent_id` in `locale`'s menu.
    pub async fn next_position(locale: Locale, parent_id: Option<i64>) -> laravel::Result<i32> {
        let last = MenuItem::query()
            .filter(MenuItem::locale.eq(locale) & MenuItem::parent_id.eq(parent_id))
            .order_by(MenuItem::position.desc())
            .first()
            .await?;

        Ok(last.map_or(0, |item| item.position + 1))
    }
}

#[factory(MenuItem)]
pub struct MenuItemFactory;

impl MenuItemFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<MenuItem> {
        create!(MenuItem {
            label: fake.word(),
            link_type: LinkType::Url,
            parent_id: None::<i64>,
            page_id: None::<i64>,
            content_type_id: None::<i64>,
            url: Some(String::from("/")),
        })
    }
}
