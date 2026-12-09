use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::EntryStatus;
use crate::support::i18n::Locale;

/// A standalone page, such as "About", with its own address under `/pages/`.
#[model]
pub struct Page {
    pub id: i64,
    pub title: String,
    pub slug: String,
    #[default]
    pub locale: Locale,
    pub body: String,
    #[default]
    pub status: EntryStatus,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Page {
    pub fn is_published() -> laravel::db::Condition {
        Page::status.eq(EntryStatus::Published)
    }

    pub fn url(&self) -> String {
        self.locale.url(&format!("/pages/{}", self.slug))
    }
}

#[factory(Page)]
pub struct PageFactory;

impl PageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Page> {
        create!(Page {
            title: fake.sentence(),
            slug: fake.unique().slug(),
            body: fake.paragraph(),
            status: EntryStatus::Draft,
            published_at: None::<Timestamp>,
        })
    }

    pub fn published(self) -> Self {
        self.state(|page, _| page.status(EntryStatus::Published).published_at(laravel::now()))
    }
}
