use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{ContentType, Role, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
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

    pub fn update(user: &User, entry: &Entry) -> Access {
        if user.role == Role::Editor || entry.is_owned_by(user) {
            Access::allow()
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
