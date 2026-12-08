use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use laravel::view::View;
use serde::Serialize;
use serde_json::Value;

use crate::models::{AuditLog, ContentType, Entry, EntryPolicy, EntryStatus, FieldDef, FieldKind, Media, User};
use crate::support::fields::{self, FieldInput};
use crate::support::i18n::Locale;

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
    /// Only read when the entry is created: an entry's language never changes afterwards.
    locale: Option<Locale>,
    translation_of: Option<i64>,
}

#[laravel::query]
pub struct EntryFilters {
    locale: Option<Locale>,
    status: Option<EntryStatus>,
    #[validate(max_length(200))]
    search: Option<String>,
}

#[laravel::query]
pub struct NewEntry {
    locale: Option<Locale>,
    translation_of: Option<i64>,
}

#[derive(Serialize)]
struct TranslationLink {
    code: &'static str,
    label: &'static str,
    status: Option<EntryStatus>,
    url: Option<String>,
    current: bool,
}

#[derive(Serialize)]
struct Choice {
    id: i64,
    label: String,
    /// Images only: shown beside the picker so the editor sees what they chose.
    preview: Option<String>,
}

#[derive(Serialize)]
struct EntryRow {
    id: i64,
    title: String,
    slug: String,
    status: EntryStatus,
    locale: Locale,
    public_url: String,
    author: Option<String>,
    updated_at: Timestamp,
    can_view: bool,
    can_edit: bool,
}

pub async fn index(
    content_type: ContentType,
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<EntryFilters>,
) -> laravel::Result<View> {
    let search = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty());
    let page = Entry::query()
        .filter(Entry::content_type_id.eq(content_type.id))
        .filter(filters.locale.map(|locale| Entry::locale.eq(locale)))
        .filter(filters.status.map(|status| Entry::status.eq(status)))
        .filter(search.map(|search| Entry::title.contains(search)))
        .with(Entry::author)
        .order_by(Entry::updated_at.desc())
        .order_by(Entry::id.desc())
        .paginate(20)
        .await?
        .with_query_string();

    let mut rows = Vec::new();
    for entry in page.items() {
        rows.push(EntryRow {
            id: entry.id,
            title: entry.title.clone(),
            slug: entry.slug.clone(),
            status: entry.status,
            locale: entry.locale,
            public_url: entry
                .locale
                .url(&format!("/content/{}/{}", content_type.slug, entry.slug)),
            author: entry.author.as_ref().map(|author| author.name.clone()),
            updated_at: entry.updated_at,
            can_view: user.can(EntryPolicy::view, entry).await?,
            can_edit: user.can(EntryPolicy::update, entry).await?,
        });
    }
    let entries = page.map(|entry| entry.id);
    let locale_filter = filters.locale.map(Locale::code);
    let status_filter = filters.status;
    let search = search.map(str::to_owned);

    Ok(view(
        "admin.entries.index",
        data! { content_type, entries, rows, locale_filter, status_filter, search },
    ))
}

pub async fn create(
    content_type: ContentType,
    Authenticated(user): Authenticated<User>,
    Query(new): Query<NewEntry>,
) -> laravel::Result<View> {
    user.authorize(EntryPolicy::create, ()).await?;

    let source = match new.translation_of {
        Some(id) => Some(translation_source(&content_type, id, &user).await?),
        None => None,
    };
    let locale = new.locale.unwrap_or_else(Locale::current);

    form(content_type, Draft::New { source, locale }, &user).await
}

pub async fn store(
    content_type: ContentType,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<EntryForm>,
) -> laravel::Result<Redirect> {
    user.authorize(EntryPolicy::create, ()).await?;
    ensure_may_publish(&user, form.status).await?;

    let locale = form.locale.unwrap_or_else(Locale::current);
    let translation_group = match form.translation_of {
        Some(id) => {
            let source = translation_source(&content_type, id, &user).await?;
            ensure_untranslated(&source, locale).await?;
            source.translation_group
        }
        None => laravel::str::uuid7(),
    };
    ensure_unique_slug(&content_type, locale, &form.slug, None).await?;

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
        locale,
        translation_group,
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
    user.authorize(EntryPolicy::view, &entry).await?;

    form(content_type, Draft::Existing(entry), &user).await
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
    ensure_unique_slug(&content_type, entry.locale, &form.slug, Some(entry.id)).await?;

    let mut data = match fields::validate(content_type.field_defs(), &form.fields).await? {
        Ok(data) => data,
        Err(errors) => return Err(errors.into()),
    };
    fields::keep_hidden_values(&entry.data, content_type.field_defs(), &mut data);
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

/// What the entry form is for: a brand-new entry, a translation of `source`, or an entry being edited.
enum Draft {
    New { source: Option<Entry>, locale: Locale },
    Existing(Entry),
}

async fn form(content_type: ContentType, draft: Draft, user: &User) -> laravel::Result<View> {
    let empty = Value::Object(Default::default());
    let (entry, source, locale) = match draft {
        Draft::New { source, locale } => (None, source, locale),
        Draft::Existing(entry) => {
            let locale = entry.locale;
            (Some(entry), None, locale)
        }
    };
    let data = entry.as_ref().or(source.as_ref()).map_or(&empty, |e| &e.data);

    let values: HashMap<String, String> = content_type
        .field_defs()
        .iter()
        .map(|def| {
            let value = match data.get(&def.key) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(Value::Bool(b)) => {
                    if *b {
                        "1".into()
                    } else {
                        String::new()
                    }
                }
                Some(other) => other.to_string(),
            };
            (def.key.clone(), value)
        })
        .collect();

    let mut choices: HashMap<String, Vec<Choice>> = HashMap::new();
    for def in content_type.field_defs() {
        let current = data.get(&def.key).and_then(Value::as_i64);
        let list = match def.kind {
            FieldKind::Media => media_choices(current).await?,
            FieldKind::Relation => entry_choices(def.target_type_id, current).await?,
            _ => continue,
        };
        choices.insert(def.key.clone(), list);
    }

    let can_edit = match &entry {
        Some(entry) => user.can(EntryPolicy::update, entry).await?,
        None => true,
    };
    let can_publish = user.can(EntryPolicy::publish, ()).await?;
    let can_delete = match &entry {
        Some(entry) => user.can(EntryPolicy::delete, entry).await?,
        None => false,
    };
    // Labels follow the admin's interface language, not the entry's.
    let interface_locale = Locale::current();
    let fields: Vec<FieldDef> = content_type
        .field_defs()
        .iter()
        .map(|def| FieldDef {
            label: def.label_for(interface_locale).to_owned(),
            ..def.clone()
        })
        .collect();
    let translations = match &entry {
        Some(entry) => translation_links(&content_type, entry, user).await?,
        None => Vec::new(),
    };
    let entry_locale = locale.code();

    Ok(view(
        "admin.entries.form",
        data! {
            content_type, entry, source, entry_locale, translations, fields, values, choices, can_edit, can_publish,
            can_delete
        },
    ))
}

/// The newest images to pick from. The one the entry already uses joins them when it's older, because a picker
/// without it would clear it on the next save...
async fn media_choices(current: Option<i64>) -> laravel::Result<Vec<Choice>> {
    let images = || {
        db::table("media")
            .select(["id", "original_name", "path"])
            .filter(Media::mime.starts_with("image/"))
    };

    let mut rows: Vec<(i64, String, String)> = images().order_by(Media::id.desc()).limit(200).get().await?;
    if let Some(id) = current
        && !rows.iter().any(|(listed_id, ..)| *listed_id == id)
    {
        rows.extend(
            images()
                .filter(col("id").eq(id))
                .first::<(i64, String, String)>()
                .await?,
        );
    }

    let disk = laravel::storage::disk("public")?;
    let mut choices = Vec::with_capacity(rows.len());
    for (id, label, path) in rows {
        choices.push(Choice {
            id,
            label,
            preview: Some(disk.url(&path).await?),
        });
    }

    Ok(choices)
}

/// The entries a relation can link to, plus the one it already links to, for the same reason...
async fn entry_choices(target_type_id: Option<i64>, current: Option<i64>) -> laravel::Result<Vec<Choice>> {
    let targets = || {
        db::table("entries")
            .select(["id", "title"])
            .filter(target_type_id.map(|id| Entry::content_type_id.eq(id)))
    };

    choices(targets().order_by(Entry::title.asc()), targets(), current).await
}

/// The first 200 rows of `listed`, plus `current` from `all` when it isn't among them. Only the id and label
/// are read, so choosing among entries doesn't load their whole content.
async fn choices(listed: db::Builder, all: db::Builder, current: Option<i64>) -> laravel::Result<Vec<Choice>> {
    let mut rows: Vec<(i64, String)> = listed.limit(200).get().await?;
    if let Some(id) = current
        && !rows.iter().any(|(listed_id, _)| *listed_id == id)
    {
        rows.extend(all.filter(col("id").eq(id)).first::<(i64, String)>().await?);
    }

    Ok(rows
        .into_iter()
        .map(|(id, label)| Choice {
            id,
            label,
            preview: None,
        })
        .collect())
}

async fn translation_links(
    content_type: &ContentType,
    entry: &Entry,
    user: &User,
) -> laravel::Result<Vec<TranslationLink>> {
    let translations = entry.translations().await?;
    let mut links = Vec::new();

    for locale in Locale::ALL {
        let link = if locale == entry.locale {
            TranslationLink {
                code: locale.code(),
                label: locale.label(),
                status: Some(entry.status),
                url: None,
                current: true,
            }
        } else if let Some(translation) = translations.iter().find(|t| t.locale == locale) {
            let url = user
                .can(EntryPolicy::view, translation)
                .await?
                .then(|| edit_url(content_type, translation.id));
            TranslationLink {
                code: locale.code(),
                label: locale.label(),
                status: Some(translation.status),
                url,
                current: false,
            }
        } else {
            let url = format!(
                "/admin/content-types/{}/entries/create?translation_of={}&locale={}",
                content_type.id,
                entry.id,
                locale.code()
            );
            TranslationLink {
                code: locale.code(),
                label: locale.label(),
                status: None,
                url: Some(url),
                current: false,
            }
        };
        links.push(link);
    }

    Ok(links)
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

/// The entry being translated. A translation starts as a copy of its content and joins its translation
/// group, so it needs the same access as opening it...
async fn translation_source(content_type: &ContentType, id: i64, user: &User) -> laravel::Result<Entry> {
    let source = Entry::first_where(Entry::id.eq(id) & Entry::content_type_id.eq(content_type.id))
        .await?
        .or_abort(404)?;
    user.authorize(EntryPolicy::view, &source).await?;

    Ok(source)
}

async fn ensure_untranslated(source: &Entry, locale: Locale) -> laravel::Result<()> {
    let exists = source.locale == locale
        || Entry::query()
            .filter(Entry::translation_group.eq(source.translation_group) & Entry::locale.eq(locale))
            .exists()
            .await?;

    if exists {
        invalid!(locale => "This entry already has a version in that language.");
    }

    Ok(())
}

async fn ensure_unique_slug(
    content_type: &ContentType,
    locale: Locale,
    slug: &str,
    ignore: Option<i64>,
) -> laravel::Result<()> {
    let taken = Entry::query()
        .filter(Entry::content_type_id.eq(content_type.id) & Entry::locale.eq(locale) & Entry::slug.eq(slug))
        .filter(ignore.map(|id| Entry::id.ne(id)))
        .exists()
        .await?;

    if taken {
        invalid!(slug => "Another entry of this type in this language already uses that slug.");
    }

    Ok(())
}
