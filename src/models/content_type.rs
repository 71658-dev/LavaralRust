use laravel::cache;
use laravel::db::Json;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use super::Entry;
use crate::support::i18n::Locale;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    Textarea,
    RichText,
    Number,
    Boolean,
    Date,
    Datetime,
    Email,
    Url,
    Select,
    Media,
    Relation,
}

impl FieldKind {
    pub const ALL: [FieldKind; 12] = [
        FieldKind::Text,
        FieldKind::Textarea,
        FieldKind::RichText,
        FieldKind::Number,
        FieldKind::Boolean,
        FieldKind::Date,
        FieldKind::Datetime,
        FieldKind::Email,
        FieldKind::Url,
        FieldKind::Select,
        FieldKind::Media,
        FieldKind::Relation,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FieldKind::Text => "Text",
            FieldKind::Textarea => "Long text",
            FieldKind::RichText => "Rich text (Markdown)",
            FieldKind::Number => "Number",
            FieldKind::Boolean => "Yes / no",
            FieldKind::Date => "Date",
            FieldKind::Datetime => "Date and time",
            FieldKind::Email => "Email",
            FieldKind::Url => "URL",
            FieldKind::Select => "Choice list",
            FieldKind::Media => "Image",
            FieldKind::Relation => "Link to entry",
        }
    }
}

/// One admin-defined field of a content type. `key` names the value inside `entries.data`...
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldDef {
    pub key: String,
    pub label: String,
    /// Shown instead of `label` to readers and editors using Traditional Chinese. Optional, so field
    /// definitions saved before it existed still load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_zh_tw: Option<String>,
    pub kind: FieldKind,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub help: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub max_length: Option<u32>,
    #[serde(default)]
    pub target_type_id: Option<i64>,
}

impl FieldDef {
    pub fn label_for(&self, locale: Locale) -> &str {
        match (locale, &self.label_zh_tw) {
            (Locale::ZhTw, Some(label)) => label,
            _ => &self.label,
        }
    }
}

#[model]
pub struct ContentType {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub fields: Json<Vec<FieldDef>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[has_many]
    pub entries: HasMany<Entry>,
}

const CATEGORIES_KEY: &str = "content_types:categories";

impl ContentType {
    pub fn field_defs(&self) -> &[FieldDef] {
        &self.fields.0
    }

    /// The choices of every content type's Category field, in the order they were defined. Cached until
    /// [`ContentType::forget_categories`] runs after a content type is saved or deleted.
    pub async fn categories() -> laravel::Result<Vec<String>> {
        cache::remember(CATEGORIES_KEY, 1.day(), async || {
            let mut categories: Vec<String> = Vec::new();

            for content_type in ContentType::query().order_by(ContentType::id.asc()).get().await? {
                let choices = content_type
                    .field_defs()
                    .iter()
                    .filter(|def| def.key == "category" && def.kind == FieldKind::Select)
                    .flat_map(|def| def.options.iter());
                for choice in choices {
                    if !categories.contains(choice) {
                        categories.push(choice.clone());
                    }
                }
            }

            Ok(categories)
        })
        .await
    }

    pub async fn forget_categories() -> laravel::Result<()> {
        cache::forget(CATEGORIES_KEY).await?;

        Ok(())
    }
}

#[factory(ContentType)]
pub struct ContentTypeFactory;

impl ContentTypeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ContentType> {
        let fields = Json(vec![FieldDef {
            key: "body".into(),
            label: "Body".into(),
            label_zh_tw: None,
            kind: FieldKind::RichText,
            required: false,
            help: None,
            options: vec![],
            max_length: None,
            target_type_id: None,
        }]);

        create!(ContentType {
            name: fake.word(),
            slug: fake.unique().slug(),
            description: None::<String>,
            fields,
        })
    }
}
