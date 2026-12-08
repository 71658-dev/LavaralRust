use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{ContentType, Role, User};
use crate::support::i18n::Locale;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EntryStatus {
    Draft,
    Published,
}

#[model]
pub struct Entry {
    pub id: i64,
    pub content_type_id: i64,
    pub title: String,
    pub slug: String,
    #[default]
    pub status: EntryStatus,
    pub data: serde_json::Value,
    pub author_id: Option<i64>,
    pub published_at: Option<Timestamp>,
    #[default]
    pub locale: Locale,
    #[default]
    pub translation_group: Uuid,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub content_type: BelongsTo<ContentType>,
    #[belongs_to]
    pub author: BelongsTo<Option<User>>,
}

impl Entry {
    pub fn is_published() -> laravel::db::Condition {
        Entry::status.eq(EntryStatus::Published)
    }

    /// The same content in the other languages it has been translated into.
    pub async fn translations(&self) -> laravel::Result<Vec<Entry>> {
        Entry::query()
            .filter(Entry::translation_group.eq(self.translation_group) & Entry::id.ne(self.id))
            .get()
            .await
    }

    /// A text value from the entry's custom fields, such as its `summary`; blank counts as missing.
    pub fn text(&self, key: &str) -> Option<String> {
        self.data
            .get(key)
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(String::from)
    }

    pub fn is_owned_by(&self, user: &User) -> bool {
        self.author_id == Some(user.id)
    }
}

pub struct EntryPolicy;

#[policy]
impl EntryPolicy {
    fn before(user: &User) -> Option<bool> {
        if !user.is_active {
            return Some(false);
        }

        (user.role == Role::Admin).then_some(true)
    }

    pub fn create(_user: &User) -> bool {
        true
    }

    /// Editors open any entry. Authors open their own, including published ones they may read and translate
    /// but no longer change...
    pub fn view(user: &User, entry: &Entry) -> Access {
        if user.role == Role::Editor || entry.is_owned_by(user) {
            Access::allow()
        } else {
            Access::deny("You can only open your own entries.")
        }
    }

    /// Once an editor publishes an entry, only an editor changes it. Otherwise its author could take it down by
    /// saving it as a draft, and then delete it...
    pub fn update(user: &User, entry: &Entry) -> Access {
        let own_draft = entry.is_owned_by(user) && entry.status == EntryStatus::Draft;

        if user.role == Role::Editor || own_draft {
            Access::allow()
        } else if entry.is_owned_by(user) {
            Access::deny("Only an editor can change a published entry.")
        } else {
            Access::deny("You can only edit your own entries.")
        }
    }

    pub fn publish(user: &User) -> Access {
        if user.role == Role::Editor {
            Access::allow()
        } else {
            Access::deny("Only editors and admins can publish.")
        }
    }

    pub fn delete(user: &User, entry: &Entry) -> Access {
        let own_draft = entry.is_owned_by(user) && entry.status == EntryStatus::Draft;

        if user.role == Role::Editor || own_draft {
            Access::allow()
        } else {
            Access::deny("You can only delete your own drafts.")
        }
    }
}

#[factory(Entry)]
pub struct EntryFactory;

impl EntryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Entry> {
        create!(Entry {
            content_type: ContentType::factory(),
            title: fake.sentence(),
            slug: fake.unique().slug(),
            status: EntryStatus::Draft,
            data: (json!({})),
            author_id: None::<i64>,
            published_at: None::<Timestamp>,
        })
    }

    pub fn published(self) -> Self {
        self.state(|entry, _| entry.status(EntryStatus::Published).published_at(laravel::now()))
    }
}
