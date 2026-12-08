use std::collections::HashSet;

use laravel::db::Json;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use laravel::view::View;
use serde::Serialize;

use crate::models::{AuditLog, ContentType, FieldDef, FieldKind, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ContentTypeForm {
    #[validate(required, max_length(100))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, max_length(100), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z"))]
    slug: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    #[serde(default)]
    fields: Vec<FieldRow>,
}

#[laravel::input]
pub struct FieldRow {
    key: Option<String>,
    label: Option<String>,
    label_zh_tw: Option<String>,
    kind: Option<String>,
    #[serde(default)]
    required: bool,
    help: Option<String>,
    options: Option<String>,
    max_length: Option<String>,
    target_type_id: Option<String>,
}

#[derive(Serialize)]
struct KindOption {
    value: FieldKind,
    label: &'static str,
}

pub async fn index() -> laravel::Result<View> {
    let content_types = ContentType::query().order_by(ContentType::name.asc()).get().await?;

    Ok(view("admin.content_types.index", data! { content_types }))
}

pub async fn create() -> laravel::Result<View> {
    form(None).await
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ContentTypeForm>,
) -> laravel::Result<Redirect> {
    let fields = Json(parse_fields(&form.fields).await?);
    ensure_unique_slug(&form.slug, None).await?;

    let content_type = create!(ContentType {
        name: &form.name,
        slug: &form.slug,
        description: form.description.clone(),
        fields,
    })
    .await?;

    AuditLog::record(
        Some(user.id),
        "content_type.created",
        Some(("content_type", content_type.id)),
        None,
        None,
    )
    .await?;
    ContentType::forget_categories().await?;

    Ok(Redirect::to(format!("/admin/content-types/{}/edit", content_type.id)).with("status", "Content type created."))
}

pub async fn edit(content_type: ContentType) -> laravel::Result<View> {
    form(Some(content_type)).await
}

pub async fn update(
    mut content_type: ContentType,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ContentTypeForm>,
) -> laravel::Result<Redirect> {
    let fields = Json(parse_fields(&form.fields).await?);
    ensure_unique_slug(&form.slug, Some(content_type.id)).await?;

    update!(content_type {
        name: &form.name,
        slug: &form.slug,
        description: form.description.clone(),
        fields,
    })
    .await?;

    AuditLog::record(
        Some(user.id),
        "content_type.updated",
        Some(("content_type", content_type.id)),
        None,
        None,
    )
    .await?;
    ContentType::forget_categories().await?;

    Ok(Redirect::back().with("status", "Content type saved."))
}

pub async fn destroy(content_type: ContentType, Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let id = content_type.id;
    content_type.delete().await?;
    AuditLog::record(
        Some(user.id),
        "content_type.deleted",
        Some(("content_type", id)),
        None,
        None,
    )
    .await?;
    ContentType::forget_categories().await?;

    Ok(Redirect::to("/admin/content-types").with("status", "Content type and its entries deleted."))
}

async fn form(content_type: Option<ContentType>) -> laravel::Result<View> {
    let others = ContentType::query().order_by(ContentType::name.asc()).get().await?;
    let kinds: Vec<KindOption> = FieldKind::ALL
        .iter()
        .map(|&value| KindOption {
            value,
            label: value.label(),
        })
        .collect();

    let rows: Vec<FieldDef> = content_type
        .as_ref()
        .map(|ct| ct.field_defs().to_vec())
        .unwrap_or_default();

    Ok(view(
        "admin.content_types.form",
        data! { content_type, rows, kinds, others },
    ))
}

async fn ensure_unique_slug(slug: &str, ignore: Option<i64>) -> laravel::Result<()> {
    let taken = ContentType::query()
        .filter(ContentType::slug.eq(slug))
        .filter(ignore.map(|id| ContentType::id.ne(id)))
        .exists()
        .await?;

    if taken {
        laravel::validation::invalid!(slug => "That slug is already used by another content type.");
    }

    Ok(())
}

/// Turns the submitted field rows into definitions. Rows without a key are treated as blank and skipped...
async fn parse_fields(rows: &[FieldRow]) -> laravel::Result<Vec<FieldDef>> {
    let mut errors = InvalidInput::new();
    let mut seen = HashSet::new();
    let mut defs = Vec::new();

    for (index, row) in rows.iter().enumerate() {
        let Some(key) = row.key.as_deref().map(str::trim).filter(|k| !k.is_empty()) else {
            continue;
        };
        let error_key = |name: &str| format!("fields.{index}.{name}");

        if !is_valid_key(key) {
            errors.add(
                error_key("key"),
                "Keys must start with a letter and use only lowercase letters, digits and underscores (max 64).",
            );
        } else if !seen.insert(key.to_string()) {
            errors.add(error_key("key"), format!("The key `{key}` is used twice."));
        }

        let label = row.label.as_deref().map(str::trim).unwrap_or_default();
        if label.is_empty() || label.chars().count() > 100 {
            errors.add(
                error_key("label"),
                "Each field needs a label of at most 100 characters.",
            );
        }

        let label_zh_tw = row
            .label_zh_tw
            .as_deref()
            .map(str::trim)
            .filter(|label| !label.is_empty());
        if label_zh_tw.is_some_and(|label| label.chars().count() > 100) {
            errors.add(
                error_key("label_zh_tw"),
                "Each field needs a label of at most 100 characters.",
            );
        }

        let kind = row
            .kind
            .as_deref()
            .and_then(|k| serde_json::from_value::<FieldKind>(k.into()).ok());
        let Some(kind) = kind else {
            errors.add(error_key("kind"), "Choose a field type.");
            continue;
        };

        let options: Vec<String> = row
            .options
            .as_deref()
            .unwrap_or_default()
            .split([',', '\n'])
            .map(str::trim)
            .filter(|o| !o.is_empty())
            .map(String::from)
            .collect();

        if kind == FieldKind::Select && options.is_empty() {
            errors.add(error_key("options"), "A choice list needs at least one option.");
        }

        let max_length = match row.max_length.as_deref() {
            None => None,
            Some(raw) => match raw.parse::<u32>() {
                Ok(n) if n > 0 => Some(n),
                _ => {
                    errors.add(error_key("max_length"), "Max length must be a positive whole number.");
                    None
                }
            },
        };

        let mut target_type_id = None;
        if kind == FieldKind::Relation {
            match row.target_type_id.as_deref().and_then(|t| t.parse::<i64>().ok()) {
                Some(id) if ContentType::find(id).await?.is_some() => target_type_id = Some(id),
                _ => {
                    errors.add(
                        error_key("target_type_id"),
                        "Choose which content type this field links to.",
                    );
                }
            }
        }

        defs.push(FieldDef {
            key: key.to_string(),
            label: label.to_string(),
            label_zh_tw: label_zh_tw.map(String::from),
            kind,
            required: row.required,
            help: row.help.clone().filter(|h| !h.trim().is_empty()),
            options: if kind == FieldKind::Select { options } else { vec![] },
            max_length,
            target_type_id,
        });
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(defs)
}

fn is_valid_key(key: &str) -> bool {
    let mut chars = key.chars();

    key.len() <= 64
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}
