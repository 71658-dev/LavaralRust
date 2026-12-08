use std::collections::HashMap;

use laravel::time::civil;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value};

use crate::models::{Entry, FieldDef, FieldKind, Media};

pub type FieldInput = HashMap<String, Option<String>>;

/// Validates submitted values against a content type's field definitions and returns the JSON to store.
///
/// Unknown keys are dropped. Errors are keyed `fields.<key>` so templates can show them next to each input...
pub async fn validate(defs: &[FieldDef], input: &FieldInput) -> laravel::Result<Result<Value, InvalidInput>> {
    let mut data = Map::new();
    let mut errors = InvalidInput::new();

    for def in defs {
        let raw = input
            .get(&def.key)
            .and_then(|v| v.as_deref())
            .map(str::trim)
            .filter(|v| !v.is_empty());

        match parse(def, raw).await? {
            Ok(Some(value)) => {
                data.insert(def.key.clone(), value);
            }
            Ok(None) if def.required && def.kind != FieldKind::Boolean => {
                errors.add(
                    format!("fields.{}", def.key),
                    format!("The {} field is required.", def.label),
                );
            }
            Ok(None) => {}
            Err(message) => {
                errors.add(format!("fields.{}", def.key), message);
            }
        }
    }

    Ok(if errors.is_empty() {
        Ok(Value::Object(data))
    } else {
        Err(errors)
    })
}

/// Copies over the stored values of fields the content type no longer has. Removing a field only hides it,
/// so adding it back brings its values back...
pub fn keep_hidden_values(stored: &Value, defs: &[FieldDef], data: &mut Value) {
    let (Some(stored), Some(data)) = (stored.as_object(), data.as_object_mut()) else {
        return;
    };

    for (key, value) in stored {
        if !defs.iter().any(|def| def.key == *key) {
            data.insert(key.clone(), value.clone());
        }
    }
}

/// Parses one raw value. `Ok(None)` means the field was left empty...
async fn parse(def: &FieldDef, raw: Option<&str>) -> laravel::Result<Result<Option<Value>, String>> {
    if def.kind == FieldKind::Boolean {
        return Ok(Ok(Some(Value::Bool(matches!(raw, Some("1" | "on" | "true" | "yes"))))));
    }

    let Some(raw) = raw else {
        return Ok(Ok(None));
    };

    let label = &def.label;

    if let Some(max) = def.max_length
        && raw.chars().count() > max as usize
    {
        return Ok(Err(format!(
            "The {label} field must not be longer than {max} characters."
        )));
    }

    let value = match def.kind {
        FieldKind::Text | FieldKind::Textarea | FieldKind::RichText => text(raw, def.kind),
        FieldKind::Number => number(raw).ok_or_else(|| format!("The {label} field must be a number.")),
        FieldKind::Date => raw
            .parse::<civil::Date>()
            .map(|_| Value::String(raw.into()))
            .map_err(|_| format!("The {label} field must be a valid date.")),
        FieldKind::Datetime => raw
            .parse::<civil::DateTime>()
            .map(|_| Value::String(raw.into()))
            .map_err(|_| format!("The {label} field must be a valid date and time.")),
        FieldKind::Email => is_email(raw)
            .then(|| Value::String(raw.to_lowercase()))
            .ok_or_else(|| format!("The {label} field must be a valid email address.")),
        FieldKind::Url => is_web_url(raw)
            .then(|| Value::String(raw.into()))
            .ok_or_else(|| format!("The {label} field must be an http or https URL.")),
        FieldKind::Select => def
            .options
            .iter()
            .any(|option| option == raw)
            .then(|| Value::String(raw.into()))
            .ok_or_else(|| format!("The selected {label} is invalid.")),
        FieldKind::Media => return media(raw, label).await,
        FieldKind::Relation => return relation(raw, def).await,
        FieldKind::Boolean => unreachable!(),
    };

    Ok(value.map(Some))
}

fn text(raw: &str, kind: FieldKind) -> Result<Value, String> {
    let limit = if kind == FieldKind::Text { 1_000 } else { 100_000 };

    if raw.chars().count() > limit {
        return Err(format!("This field must not be longer than {limit} characters."));
    }

    Ok(Value::String(raw.into()))
}

fn number(raw: &str) -> Option<Value> {
    if let Ok(int) = raw.parse::<i64>() {
        return Some(Value::from(int));
    }

    raw.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .and_then(serde_json::Number::from_f64)
        .map(Value::Number)
}

fn is_email(raw: &str) -> bool {
    let Some((local, domain)) = raw.split_once('@') else {
        return false;
    };

    raw.len() <= 254
        && !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !raw
            .chars()
            .any(|c| c.is_whitespace() || c == '<' || c == '>' || c == '"')
        && !domain.contains('@')
}

/// Only http(s) URLs are accepted, so a stored value can never become a `javascript:` link...
pub fn is_web_url(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));

    raw.len() <= 2_048
        && rest.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
        && !raw
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '<' || c == '>')
}

async fn media(raw: &str, label: &str) -> laravel::Result<Result<Option<Value>, String>> {
    let Ok(id) = raw.parse::<i64>() else {
        return Ok(Err(format!("The selected {label} is invalid.")));
    };

    Ok(if Media::find(id).await?.is_some_and(|media| media.is_image()) {
        Ok(Some(Value::from(id)))
    } else {
        Err(format!("The selected {label} is invalid."))
    })
}

async fn relation(raw: &str, def: &FieldDef) -> laravel::Result<Result<Option<Value>, String>> {
    let invalid = || format!("The selected {} is invalid.", def.label);

    let Ok(id) = raw.parse::<i64>() else {
        return Ok(Err(invalid()));
    };

    let mut query = Entry::query().filter(Entry::id.eq(id));

    if let Some(target) = def.target_type_id {
        query = query.filter(Entry::content_type_id.eq(target));
    }

    Ok(if query.exists().await? {
        Ok(Some(Value::from(id)))
    } else {
        Err(invalid())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(kind: FieldKind) -> FieldDef {
        FieldDef {
            key: "f".into(),
            label: "F".into(),
            label_zh_tw: None,
            kind,
            required: false,
            help: None,
            options: vec!["red".into(), "blue".into()],
            max_length: None,
            target_type_id: None,
        }
    }

    #[tokio::test]
    async fn parses_scalar_kinds() {
        let cases = [
            (FieldKind::Text, "hello", Some(Value::from("hello"))),
            (FieldKind::Number, "42", Some(Value::from(42))),
            (FieldKind::Number, "4.5", Some(Value::from(4.5))),
            (FieldKind::Date, "2026-12-03", Some(Value::from("2026-12-03"))),
            (
                FieldKind::Datetime,
                "2026-12-03T10:30",
                Some(Value::from("2026-12-03T10:30")),
            ),
            (FieldKind::Email, "A@Example.com", Some(Value::from("a@example.com"))),
            (
                FieldKind::Url,
                "https://example.com/x",
                Some(Value::from("https://example.com/x")),
            ),
            (FieldKind::Select, "red", Some(Value::from("red"))),
            (FieldKind::Boolean, "1", Some(Value::Bool(true))),
        ];

        for (kind, raw, expected) in cases {
            assert_eq!(parse(&def(kind), Some(raw)).await.unwrap(), Ok(expected), "{kind:?}");
        }
    }

    #[tokio::test]
    async fn rejects_bad_values() {
        let cases = [
            (FieldKind::Number, "abc"),
            (FieldKind::Number, "NaN"),
            (FieldKind::Date, "2026-13-40"),
            (FieldKind::Email, "not-an-email"),
            (FieldKind::Url, "javascript:alert(1)"),
            (FieldKind::Url, "https:///nohost"),
            (FieldKind::Select, "green"),
        ];

        for (kind, raw) in cases {
            assert!(
                parse(&def(kind), Some(raw)).await.unwrap().is_err(),
                "{kind:?} accepted {raw}"
            );
        }
    }

    #[tokio::test]
    async fn unchecked_boolean_is_false() {
        assert_eq!(
            parse(&def(FieldKind::Boolean), None).await.unwrap(),
            Ok(Some(Value::Bool(false)))
        );
    }

    #[tokio::test]
    async fn enforces_max_length() {
        let mut short = def(FieldKind::Text);
        short.max_length = Some(3);

        assert!(parse(&short, Some("abcd")).await.unwrap().is_err());
    }

    #[tokio::test]
    async fn required_fields_and_unknown_keys() {
        let mut required = def(FieldKind::Text);
        required.required = true;

        let input: FieldInput = [("f".to_string(), None), ("evil".to_string(), Some("x".into()))].into();
        assert!(validate(&[required.clone()], &input).await.unwrap().is_err());

        let input: FieldInput = [
            ("f".to_string(), Some("ok".into())),
            ("evil".to_string(), Some("x".into())),
        ]
        .into();
        let data = validate(&[required], &input).await.unwrap().unwrap();
        assert_eq!(data, serde_json::json!({ "f": "ok" }));
    }
}
