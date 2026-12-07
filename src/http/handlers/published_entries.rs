use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::view::{self, View};
use serde::Serialize;
use serde_json::Value;

use crate::models::{ContentType, Entry, EntryStatus, FieldDef, FieldKind, Media};
use crate::support::i18n::Locale;
use crate::support::{fields, markdown};

#[derive(Serialize)]
pub struct EntryCard {
    pub title: String,
    pub url: String,
    pub type_name: String,
    pub type_url: String,
    pub published_at: Option<Timestamp>,
    pub summary: Option<String>,
    pub category: Option<String>,
    /// The author's "Published on" date when they set one, as `YYYY-MM-DD`.
    pub published_on: Option<String>,
}

impl From<&Entry> for EntryCard {
    fn from(entry: &Entry) -> Self {
        let content_type = &entry.content_type;

        Self {
            title: entry.title.clone(),
            url: entry
                .locale
                .url(&format!("/content/{}/{}", content_type.slug, entry.slug)),
            type_name: content_type.name.clone(),
            type_url: entry.locale.url(&format!("/content/{}", content_type.slug)),
            published_at: entry.published_at,
            summary: entry.text("summary"),
            category: entry.text("category"),
            published_on: entry.text("published_on"),
        }
    }
}

/// Where the language switcher sends a reader of this page, for each language.
#[derive(Serialize)]
pub struct Alternate {
    pub code: &'static str,
    pub label: &'static str,
    pub url: String,
}

impl Alternate {
    pub fn all(url: impl Fn(Locale) -> String) -> Vec<Alternate> {
        Locale::ALL
            .into_iter()
            .map(|locale| Alternate {
                code: locale.code(),
                label: locale.label(),
                url: url(locale),
            })
            .collect()
    }
}

/// A field value prepared for display. Only `html` is ever printed unescaped, and it is sanitized here...
#[derive(Serialize)]
pub struct RenderedField {
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
    pub text: Option<String>,
    pub html: Option<String>,
    pub url: Option<String>,
}

pub async fn show(Params((type_slug, slug)): Params<(String, String)>) -> laravel::Result<View> {
    let content_type = ContentType::first_where(ContentType::slug.eq(&type_slug))
        .await?
        .or_abort(404)?;

    let locale = Locale::current();

    let entry = Entry::first_where(
        Entry::content_type_id.eq(content_type.id)
            & Entry::locale.eq(locale)
            & Entry::slug.eq(&slug)
            & Entry::is_published(),
    )
    .await?
    .or_abort(404)?;

    let translations: Vec<Entry> = entry
        .translations()
        .await?
        .into_iter()
        .filter(|t| t.status == EntryStatus::Published)
        .collect();
    let alternates = Alternate::all(|other| match translations.iter().find(|t| t.locale == other) {
        Some(translation) => other.url(&format!("/content/{}/{}", content_type.slug, translation.slug)),
        None if other == locale => other.url(&format!("/content/{}/{}", content_type.slug, entry.slug)),
        None => other.url("/"),
    });

    let mut fields = Vec::new();

    for def in content_type.field_defs() {
        if let Some(field) = render(def, entry.data.get(&def.key), locale).await? {
            fields.push(field);
        }
    }

    let custom = format!("content.{}", content_type.slug);
    let template = if view::exists(&custom) {
        custom
    } else {
        "content.default".to_string()
    };

    let read_next = read_next(&entry).await?.as_ref().map(EntryCard::from);

    Ok(view(
        &template,
        data! { content_type, entry, fields, alternates, read_next },
    ))
}

/// The entry published just before this one in the same language, or the newest other one when this is the oldest.
async fn read_next(entry: &Entry) -> laravel::Result<Option<Entry>> {
    let others = Entry::locale.eq(entry.locale) & Entry::is_published() & Entry::id.ne(entry.id);

    if let Some(published_at) = entry.published_at {
        let older = Entry::query()
            .filter(others.clone() & Entry::published_at.lt(published_at))
            .with(Entry::content_type)
            .order_by(Entry::published_at.desc())
            .first()
            .await?;
        if older.is_some() {
            return Ok(older);
        }
    }

    Entry::query()
        .filter(others)
        .with(Entry::content_type)
        .order_by(Entry::published_at.desc())
        .first()
        .await
}

async fn render(def: &FieldDef, value: Option<&Value>, locale: Locale) -> laravel::Result<Option<RenderedField>> {
    let Some(value) = value.filter(|v| !v.is_null()) else {
        return Ok(None);
    };

    let mut field = RenderedField {
        key: def.key.clone(),
        label: def.label.clone(),
        kind: def.kind,
        text: None,
        html: None,
        url: None,
    };

    match def.kind {
        FieldKind::RichText => field.html = value.as_str().map(markdown::to_safe_html),
        FieldKind::Boolean => field.text = Some(if value.as_bool() == Some(true) { "Yes" } else { "No" }.into()),
        FieldKind::Url => {
            field.text = value.as_str().map(String::from);
            // Saving checks this too, but a field may have held other text before an admin made it a URL field...
            field.url = field.text.clone().filter(|url| fields::is_web_url(url));
        }
        FieldKind::Media => {
            let Some(media) = (match value.as_i64() {
                Some(id) => Media::find(id).await?,
                None => None,
            }) else {
                return Ok(None);
            };

            field.text = Some(media.original_name.clone());
            field.url = Some(media.url().await?);
        }
        FieldKind::Relation => {
            let Some(target) = (match value.as_i64() {
                Some(id) => related_entry(id, locale).await?,
                None => None,
            }) else {
                return Ok(None);
            };

            let card = EntryCard::from(&target);
            field.text = Some(card.title);
            field.url = Some(card.url);
        }
        _ => {
            field.text = Some(match value {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            });
        }
    }

    Ok(Some(field))
}

/// The linked entry in the reader's language when it has been translated, else as it was linked...
async fn related_entry(id: i64, locale: Locale) -> laravel::Result<Option<Entry>> {
    let Some(target) = Entry::query()
        .filter(Entry::id.eq(id) & Entry::is_published())
        .with(Entry::content_type)
        .first()
        .await?
    else {
        return Ok(None);
    };
    if target.locale == locale {
        return Ok(Some(target));
    }

    let translated = Entry::query()
        .filter(
            Entry::translation_group.eq(target.translation_group) & Entry::locale.eq(locale) & Entry::is_published(),
        )
        .with(Entry::content_type)
        .first()
        .await?;

    Ok(translated.or(Some(target)))
}
