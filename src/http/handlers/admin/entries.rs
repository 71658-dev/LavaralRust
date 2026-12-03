use std::collections::HashMap;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;
use serde_json::Value;

use crate::models::{AuditLog, ContentType, Entry, EntryPolicy, EntryStatus, FieldKind, Media, User};
use crate::support::fields::{self, FieldInput};

#[laravel::input]
#[validate(authenticated)]
pub struct EntryForm {
    #[validate(required, max_length(255))]
    title: String,
    #[transform(lowercase)]
    #[validate(required, max_length(200), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z"))]
    slug: String,
    status: EntryStatus,
    #[serde(default)]
    fields: FieldInput,
}

#[derive(Serialize)]
struct Choice {
    id: i64,
    label: String,
}

#[derive(Serialize)]
struct EntryRow {
    id: i64,
    title: String,
    slug: String,
    status: EntryStatus,
    author: Option<String>,
    updated_at: Timestamp,
    can_edit: bool,
}

pub async fn index(content_type: ContentType, Authenticated(user): Authenticated<User>) -> laravel::Result<View> {
    let page = Entry::query()
        .filter(Entry::content_type_id.eq(content_type.id))
        .with(Entry::author)
        .order_by(Entry::updated_at.desc())
        .order_by(Entry::id.desc())
        .paginate(20)
        .await?;

    let mut rows = Vec::new();
    for entry in page.items() {
        rows.push(EntryRow {
            id: entry.id,
            title: entry.title.clone(),
            slug: entry.slug.clone(),
            status: entry.status,
            author: entry.author.as_ref().map(|author| author.name.clone()),
            updated_at: entry.updated_at,
            can_edit: user.can(EntryPolicy::update, entry).await?,
        });
    }
    let entries = page.map(|entry| entry.id);

    Ok(view("admin.entries.index", data! { content_type, entries, rows }))
}

pub async fn create(content_type: ContentType, Authenticated(user): Authenticated<User>) -> laravel::Result<View> {
    user.authorize(EntryPolicy::create, ()).await?;

    form(content_type, None, &user).await
}

pub async fn store(
    content_type: ContentType,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<EntryForm>,
) -> laravel::Result<Redirect> {
    user.authorize(EntryPolicy::create, ()).await?;
    ensure_may_publish(&user, form.status).await?;
    ensure_unique_slug(&content_type, &form.slug, None).await?;

    let data = match fields::validate(content_type.field_defs(), &form.fields).await? {
        Ok(data) => data,
        Err(errors) => return Err(errors.into()),
    };
    let published_at = (form.status == EntryStatus::Published).then(|| laravel::now().timestamp());

    let entry = create!(Entry {
        content_type: &content_type,
        title: &form.title,
        slug: &form.slug,
        status: form.status,
        data,
        author_id: Some(user.id),
        published_at,
    })
    .await?;

    AuditLog::record(Some(user.id), "entry.created", Some(("entry", entry.id)), None, None).await?;

    Ok(Redirect::to(edit_url(&content_type, entry.id)).with("status", "Entry created."))
}

pub async fn edit(
    content_type: ContentType,
    entry: Entry,
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<View> {
    ensure_belongs(&content_type, &entry)?;
    user.authorize(EntryPolicy::update, &entry).await?;

    form(content_type, Some(entry), &user).await
}

pub async fn update(
    content_type: ContentType,
    mut entry: Entry,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<EntryForm>,
) -> laravel::Result<Redirect> {
    ensure_belongs(&content_type, &entry)?;
    user.authorize(EntryPolicy::update, &entry).await?;
    ensure_may_publish(&user, form.status).await?;
    ensure_unique_slug(&content_type, &form.slug, Some(entry.id)).await?;

    let data = match fields::validate(content_type.field_defs(), &form.fields).await? {
        Ok(data) => data,
        Err(errors) => return Err(errors.into()),
    };
    let published_at = match form.status {
        EntryStatus::Published => entry.published_at.or_else(|| Some(laravel::now().timestamp())),
        EntryStatus::Draft => None,
    };

    update!(entry {
        title: &form.title,
        slug: &form.slug,
        status: form.status,
        data,
        published_at,
    })
    .await?;

    AuditLog::record(Some(user.id), "entry.updated", Some(("entry", entry.id)), None, None).await?;

    Ok(Redirect::to(edit_url(&content_type, entry.id)).with("status", "Entry saved."))
}

pub async fn destroy(
    content_type: ContentType,
    entry: Entry,
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<Redirect> {
    ensure_belongs(&content_type, &entry)?;
    user.authorize(EntryPolicy::delete, &entry).await?;

    let id = entry.id;
    entry.delete().await?;
    AuditLog::record(Some(user.id), "entry.deleted", Some(("entry", id)), None, None).await?;

    Ok(Redirect::to(format!("/admin/content-types/{}/entries", content_type.id)).with("status", "Entry deleted."))
}

async fn form(content_type: ContentType, entry: Option<Entry>, user: &User) -> laravel::Result<View> {
    let empty = Value::Object(Default::default());
    let data = entry.as_ref().map_or(&empty, |e| &e.data);

    let values: HashMap<String, String> = content_type
        .field_defs()
        .iter()
        .map(|def| {
            let value = match data.get(&def.key) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(Value::Bool(b)) => if *b { "1".into() } else { String::new() },
                Some(other) => other.to_string(),
            };
            (def.key.clone(), value)
        })
        .collect();

    let mut choices: HashMap<String, Vec<Choice>> = HashMap::new();
    for def in content_type.field_defs() {
        let list = match def.kind {
            FieldKind::Media => Media::query()
                .order_by(Media::id.desc())
                .limit(200)
                .get()
                .await?
                .into_iter()
                .map(|m| Choice { id: m.id, label: m.original_name })
                .collect(),
            FieldKind::Relation => Entry::query()
                .filter(def.target_type_id.map(|id| Entry::content_type_id.eq(id)))
                .order_by(Entry::title.asc())
                .limit(200)
                .get()
                .await?
                .into_iter()
                .map(|e| Choice { id: e.id, label: e.title })
                .collect(),
            _ => continue,
        };
        choices.insert(def.key.clone(), list);
    }

    let can_publish = user.can(EntryPolicy::publish, ()).await?;
    let can_delete = match &entry {
        Some(entry) => user.can(EntryPolicy::delete, entry).await?,
        None => false,
    };
    let fields = content_type.field_defs().to_vec();

    Ok(view(
        "admin.entries.form",
        data! { content_type, entry, fields, values, choices, can_publish, can_delete },
    ))
}

fn edit_url(content_type: &ContentType, entry_id: i64) -> String {
    format!("/admin/content-types/{}/entries/{entry_id}/edit", content_type.id)
}

fn ensure_belongs(content_type: &ContentType, entry: &Entry) -> laravel::Result<()> {
    laravel::abort_unless(entry.content_type_id == content_type.id, 404)
}

async fn ensure_may_publish(user: &User, status: EntryStatus) -> laravel::Result<()> {
    if status == EntryStatus::Published && !user.can(EntryPolicy::publish, ()).await? {
        invalid!(status => "Only editors and admins can publish. Save it as a draft for review.");
    }

    Ok(())
}

async fn ensure_unique_slug(content_type: &ContentType, slug: &str, ignore: Option<i64>) -> laravel::Result<()> {
    let taken = Entry::query()
        .filter(Entry::content_type_id.eq(content_type.id) & Entry::slug.eq(slug))
        .filter(ignore.map(|id| Entry::id.ne(id)))
        .exists()
        .await?;

    if taken {
        invalid!(slug => "Another entry of this type already uses that slug.");
    }

    Ok(())
}
