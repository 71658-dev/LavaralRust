use laravel::prelude::*;
use laravel::view::View;

use crate::models::{AuditLog, ContentType, Entry, EntryStatus, User};

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<View> {
    let content_types = ContentType::query().order_by(ContentType::name.asc()).get().await?;
    let published = Entry::query().filter(Entry::status.eq(EntryStatus::Published)).count().await?;
    let drafts = Entry::query().filter(Entry::status.eq(EntryStatus::Draft)).count().await?;

    let activity = if user.is_admin() {
        AuditLog::query().order_by(AuditLog::id.desc()).limit(15).get().await?
    } else {
        AuditLog::query()
            .filter(AuditLog::user_id.eq(user.id))
            .order_by(AuditLog::id.desc())
            .limit(10)
            .get()
            .await?
    };

    Ok(view("admin.dashboard", data! { content_types, published, drafts, activity }))
}
