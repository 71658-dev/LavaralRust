use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::view::View;
use serde::Serialize;

use crate::models::{AuditLog, ContentType, Entry, EntryPolicy, EntryStatus, User};
use crate::support::i18n::Locale;

#[derive(Serialize)]
struct RecentEntry {
    title: String,
    type_name: String,
    status: EntryStatus,
    locale: Locale,
    updated_at: Timestamp,
    url: String,
}

#[derive(Serialize)]
struct ActivityRow {
    created_at: Timestamp,
    action: String,
    detail: Option<String>,
    user: Option<String>,
    subject: Option<String>,
    ip: Option<String>,
}

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<View> {
    let content_types = ContentType::query().order_by(ContentType::name.asc()).get().await?;
    let by_status: HashMap<EntryStatus, i64> = db::table("entries")
        .select(("status", col("*").count().alias("entries")))
        .group_by(["status"])
        .get::<(EntryStatus, i64)>()
        .await?
        .into_iter()
        .collect();
    let count = |status| by_status.get(&status).copied().unwrap_or(0);
    let (published, drafts) = (count(EntryStatus::Published), count(EntryStatus::Draft));
    let users = if user.is_admin() {
        Some(User::query().count().await?)
    } else {
        None
    };
    let recent_entries = recent_entries(&user).await?;

    let logs = if user.is_admin() {
        AuditLog::query().order_by(AuditLog::id.desc()).limit(15).get().await?
    } else {
        AuditLog::query()
            .filter(AuditLog::user_id.eq(user.id))
            .order_by(AuditLog::id.desc())
            .limit(10)
            .get()
            .await?
    };
    let activity = activity_rows(logs).await?;

    Ok(view(
        "admin.dashboard",
        data! { content_types, published, drafts, users, recent_entries, activity },
    ))
}

async fn recent_entries(user: &User) -> laravel::Result<Vec<RecentEntry>> {
    let entries = Entry::query()
        .with(Entry::content_type)
        .order_by(Entry::updated_at.desc())
        .order_by(Entry::id.desc())
        .limit(5)
        .get()
        .await?;

    let mut rows = Vec::new();
    for entry in &entries {
        let type_id = entry.content_type_id;
        let url = if user.can(EntryPolicy::view, entry).await? {
            format!("/admin/content-types/{type_id}/entries/{}/edit", entry.id)
        } else {
            format!("/admin/content-types/{type_id}/entries")
        };

        rows.push(RecentEntry {
            title: entry.title.clone(),
            type_name: entry.content_type.name.clone(),
            status: entry.status,
            locale: entry.locale,
            updated_at: entry.updated_at,
            url,
        });
    }

    Ok(rows)
}

async fn activity_rows(logs: Vec<AuditLog>) -> laravel::Result<Vec<ActivityRow>> {
    let user_ids: Vec<i64> = logs.iter().filter_map(|log| log.user_id).collect();
    let names: HashMap<i64, String> = User::query()
        .filter(User::id.is_in(&user_ids))
        .get()
        .await?
        .into_iter()
        .map(|u| (u.id, u.name))
        .collect();

    Ok(logs
        .into_iter()
        .map(|log| ActivityRow {
            created_at: log.created_at,
            user: log
                .user_id
                .map(|id| names.get(&id).cloned().unwrap_or_else(|| format!("user #{id}"))),
            subject: log
                .subject_type
                .map(|kind| format!("{kind} #{}", log.subject_id.unwrap_or_default())),
            action: log.action,
            detail: log.detail,
            ip: log.ip,
        })
        .collect())
}
