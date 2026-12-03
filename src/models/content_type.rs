use laravel::db::Json;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::Entry;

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

impl ContentType {
    pub fn field_defs(&self) -> &[FieldDef] {
        &self.fields.0
    }
}

#[factory(ContentType)]
pub struct ContentTypeFactory;

impl ContentTypeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ContentType> {
        let fields = Json(vec![FieldDef {
            key: "body".into(),
            label: "Body".into(),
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
