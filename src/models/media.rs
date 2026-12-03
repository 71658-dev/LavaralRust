use laravel::auth::{Access, policy};
use laravel::model::model;
use laravel::time::Timestamp;

use super::User;

#[model]
pub struct Media {
    pub id: i64,
    pub path: String,
    pub original_name: String,
    pub mime: String,
    pub size: i64,
    pub uploaded_by: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Media {
    pub async fn url(&self) -> laravel::Result<String> {
        laravel::storage::disk("public")?.url(&self.path).await
    }
}

pub struct MediaPolicy;

#[policy]
impl MediaPolicy {
    fn before(user: &User) -> Option<bool> {
        if !user.is_active {
            return Some(false);
        }

        user.is_admin().then_some(true)
    }

    pub fn delete(user: &User, media: &Media) -> Access {
        if user.is_editor_or_admin() || media.uploaded_by == Some(user.id) {
            Access::allow()
        } else {
            Access::deny("You can only delete your own uploads.")
        }
    }
}
