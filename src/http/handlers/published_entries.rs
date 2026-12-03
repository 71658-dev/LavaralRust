use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::view::{self, View};
use serde::Serialize;
use serde_json::Value;

use crate::models::{ContentType, Entry, FieldDef, FieldKind, Media};
use crate::support::markdown;

#[derive(Serialize)]
pub struct EntryCard {
    pub title: String,
    pub url: String,
    pub type_name: String,
    pub type_url: String,
    pub published_at: Option<Timestamp>,
}

impl From<&Entry> for EntryCard {
    fn from(entry: &Entry) -> Self {
        let content_type = &entry.content_type;

        Self {
            title: entry.title.clone(),
            url: format!("/content/{}/{}", content_type.slug, entry.slug),
            type_name: content_type.name.clone(),
            type_url: format!("/content/{}", content_type.slug),
            published_at: entry.published_at,
        }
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
    let content_type = ContentType::first_where(ContentType::slug.eq(&type_slug)).await?.or_abort(404)?;

    let entry = Entry::first_where(
        Entry::content_type_id.eq(content_type.id) & Entry::slug.eq(&slug) & Entry::is_published(),
    )
    .await?
    .or_abort(404)?;

    let mut fields = Vec::new();

    for def in content_type.field_defs() {
        if let Some(field) = render(def, entry.data.get(&def.key)).await? {
            fields.push(field);
        }
    }

    let custom = format!("content.{}", content_type.slug);
    let template = if view::exists(&custom) { custom } else { "content.default".to_string() };

    Ok(view(&template, data! { content_type, entry, fields }))
}

async fn render(def: &FieldDef, value: Option<&Value>) -> laravel::Result<Option<RenderedField>> {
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
            field.url = field.text.clone();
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
                Some(id) => Entry::query()
                    .filter(Entry::id.eq(id) & Entry::is_published())
                    .with(Entry::content_type)
                    .first()
                    .await?,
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
