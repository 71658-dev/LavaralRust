use std::collections::HashMap;
use std::sync::LazyLock;

use laravel::prelude::*;
use laravel::view::minijinja::value::Kwargs;
use laravel::view::minijinja::{Environment, Error, State, Value};
use serde::{Deserialize, Serialize};

/// A language the interface and content can be written in. The first is the default and the
/// only one whose public URLs carry no prefix...
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
pub enum Locale {
    #[default]
    #[serde(rename = "en")]
    En,
    #[serde(rename = "zh-TW")]
    ZhTw,
}

impl Locale {
    pub const ALL: [Locale; 2] = [Locale::En, Locale::ZhTw];
    pub const DEFAULT: Locale = Locale::En;

    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::ZhTw => "zh-TW",
        }
    }

    /// The language's name in its own language, so a reader can find theirs in a switcher.
    pub fn label(self) -> &'static str {
        match self {
            Locale::En => "English",
            Locale::ZhTw => "繁體中文",
        }
    }

    pub fn from_code(code: &str) -> Option<Locale> {
        Locale::ALL
            .into_iter()
            .find(|locale| locale.code().eq_ignore_ascii_case(code))
    }

    /// The public URL of `path` in this language, such as `/zh-TW/content/articles`.
    pub fn url(self, path: &str) -> String {
        match (self, path) {
            (Locale::DEFAULT, _) => path.to_owned(),
            (_, "/" | "") => format!("/{}", self.code()),
            _ => format!("/{}{path}", self.code()),
        }
    }

    /// The language this request runs in, as chosen by the locale middleware.
    pub fn current() -> Locale {
        laravel::context::get("locale").unwrap_or_default()
    }

    /// The reader's saved choice, or else the best match for their browser's languages.
    pub fn preferred(request: &Request) -> Locale {
        let saved = request
            .session()
            .ok()
            .and_then(|session| session.get::<Locale>("locale"));

        saved
            .or_else(|| request.header("accept-language").and_then(Locale::from_accept_language))
            .unwrap_or_default()
    }

    fn from_accept_language(header: &str) -> Option<Locale> {
        let mut ranges: Vec<(f32, &str)> = header
            .split(',')
            .filter_map(|range| {
                let mut parts = range.split(';');
                let tag = parts.next()?.trim();
                let quality = parts
                    .find_map(|param| param.trim().strip_prefix("q="))
                    .map_or(1.0, |q| q.parse().unwrap_or(0.0));
                (quality > 0.0).then_some((quality, tag))
            })
            .collect();
        ranges.sort_by(|a, b| b.0.total_cmp(&a.0));

        ranges.into_iter().find_map(|(_, tag)| {
            let primary = tag.split('-').next().unwrap_or_default().to_ascii_lowercase();
            match primary.as_str() {
                // Traditional Chinese is the only Chinese on offer, so any Chinese reader gets it...
                "zh" => Some(Locale::ZhTw),
                "en" => Some(Locale::En),
                _ => None,
            }
        })
    }
}

#[derive(Serialize)]
pub struct LocaleOption {
    pub code: &'static str,
    pub label: &'static str,
}

pub fn options() -> Vec<LocaleOption> {
    Locale::ALL
        .into_iter()
        .map(|locale| LocaleOption {
            code: locale.code(),
            label: locale.label(),
        })
        .collect()
}

/// Translates `text` into `locale`, then fills in `:name` placeholders from `replacements`.
///
/// Text is looked up as written first. Failing that, it is matched against keys with placeholders,
/// so a message the framework built, such as "The title field is required.", finds
/// "The :attribute field is required." and its captured words are translated too.
pub fn translate(locale: Locale, text: &str, replacements: &[(String, String)]) -> String {
    let catalog = &CATALOGS[&locale];

    let mut translated = match catalog.exact.get(text) {
        Some(found) => found.clone(),
        None => catalog
            .patterns
            .iter()
            .find_map(|pattern| pattern.apply(text, catalog))
            .unwrap_or_else(|| text.to_owned()),
    };

    for (name, value) in replacements {
        translated = translated.replace(&format!(":{name}"), value);
    }

    translated
}

/// Adds `__(text, name=value…)` and `locale_url(path, code)` to the templates.
pub fn register(environment: &mut Environment<'static>) {
    environment.add_function(
        "__",
        |state: &State, text: String, kwargs: Kwargs| -> Result<String, Error> {
            let mut replacements = Vec::new();
            for name in kwargs.args() {
                let value: Value = kwargs.get(name)?;
                replacements.push((name.to_owned(), value.to_string()));
            }
            kwargs.assert_all_used()?;

            Ok(translate(view_locale(state), &text, &replacements))
        },
    );

    environment.add_function("locale_url", |state: &State, path: String, code: Option<String>| {
        let locale = code
            .as_deref()
            .and_then(Locale::from_code)
            .unwrap_or_else(|| view_locale(state));
        locale.url(&path)
    });
}

/// The page's language, falling back to the request's for macros imported from other templates,
/// which can't see the page's variables...
fn view_locale(state: &State) -> Locale {
    state
        .lookup("locale")
        .and_then(|value| value.as_str().and_then(Locale::from_code))
        .or_else(|| laravel::context::Context::current().and_then(|_| laravel::context::get("locale")))
        .unwrap_or_default()
}

static CATALOGS: LazyLock<HashMap<Locale, Catalog>> = LazyLock::new(|| {
    HashMap::from([
        (Locale::En, Catalog::parse(include_str!("../../lang/en.json"))),
        (Locale::ZhTw, Catalog::parse(include_str!("../../lang/zh-TW.json"))),
    ])
});

struct Catalog {
    exact: HashMap<String, String>,
    patterns: Vec<Pattern>,
}

impl Catalog {
    fn parse(json: &str) -> Self {
        let entries: HashMap<String, String> = serde_json::from_str(json).expect("lang files are valid JSON objects");

        let mut patterns: Vec<Pattern> = entries
            .iter()
            .filter_map(|(key, value)| Pattern::parse(key, value))
            .collect();
        // The most specific pattern wins, so "The selected :attribute is invalid." beats a looser one...
        patterns.sort_by_key(|pattern| std::cmp::Reverse(pattern.literal_len()));

        Self {
            exact: entries,
            patterns,
        }
    }
}

enum Part {
    Literal(String),
    Placeholder(String),
}

struct Pattern {
    parts: Vec<Part>,
    translation: String,
}

impl Pattern {
    fn parse(key: &str, translation: &str) -> Option<Self> {
        let mut parts = Vec::new();
        let mut literal = String::new();
        let mut chars = key.chars().peekable();

        while let Some(c) = chars.next() {
            if c == ':' && chars.peek().is_some_and(|next| next.is_ascii_alphabetic()) {
                let mut name = String::new();
                while let Some(&next) = chars
                    .peek()
                    .filter(|next| next.is_ascii_alphanumeric() || **next == '_')
                {
                    name.push(next);
                    chars.next();
                }
                if !literal.is_empty() {
                    parts.push(Part::Literal(std::mem::take(&mut literal)));
                }
                parts.push(Part::Placeholder(name));
            } else {
                literal.push(c);
            }
        }
        if !literal.is_empty() {
            parts.push(Part::Literal(literal));
        }

        parts
            .iter()
            .any(|part| matches!(part, Part::Placeholder(_)))
            .then(|| Self {
                parts,
                translation: translation.to_owned(),
            })
    }

    fn literal_len(&self) -> usize {
        self.parts
            .iter()
            .map(|part| if let Part::Literal(text) = part { text.len() } else { 0 })
            .sum()
    }

    fn apply(&self, text: &str, catalog: &Catalog) -> Option<String> {
        let mut rest = text;
        let mut pending: Option<&str> = None;
        let mut captures = Vec::new();

        for part in &self.parts {
            match part {
                Part::Literal(literal) => match pending.take() {
                    Some(name) => {
                        // A placeholder takes at least one character, then runs up to the next literal...
                        let start = rest.char_indices().nth(1)?.0;
                        let at = start + rest[start..].find(literal.as_str())?;
                        captures.push((name, &rest[..at]));
                        rest = &rest[at + literal.len()..];
                    }
                    None => rest = rest.strip_prefix(literal.as_str())?,
                },
                Part::Placeholder(name) => pending = Some(name),
            }
        }
        match pending {
            Some(name) if !rest.is_empty() => captures.push((name, rest)),
            Some(_) => return None,
            None if !rest.is_empty() => return None,
            None => {}
        }

        let mut translated = self.translation.clone();
        for (name, value) in captures {
            let value = catalog.exact.get(value).map_or(value, String::as_str);
            translated = translated.replace(&format!(":{name}"), value);
        }

        Some(translated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_exact_text_and_fills_placeholders() {
        assert_eq!(translate(Locale::ZhTw, "Log out", &[]), "登出");
        assert_eq!(
            translate(Locale::ZhTw, "Welcome back, :name", &[("name".into(), "Ann".into())]),
            "歡迎回來，Ann"
        );
        assert_eq!(
            translate(Locale::En, "Welcome back, :name", &[("name".into(), "Ann".into())]),
            "Welcome back, Ann"
        );
    }

    #[test]
    fn translates_framework_messages_through_patterns() {
        assert_eq!(
            translate(Locale::ZhTw, "The title field is required.", &[]),
            "「標題」為必填欄位。"
        );
        assert_eq!(
            translate(
                Locale::ZhTw,
                "The Price field must not be longer than 10 characters.",
                &[]
            ),
            "「Price」不可超過 10 個字元。"
        );
    }

    #[test]
    fn leaves_unknown_text_alone() {
        assert_eq!(
            translate(Locale::ZhTw, "Something nobody translated", &[]),
            "Something nobody translated"
        );
    }

    #[test]
    fn reads_the_browser_language() {
        assert_eq!(
            Locale::from_accept_language("zh-TW,zh;q=0.9,en;q=0.8"),
            Some(Locale::ZhTw)
        );
        assert_eq!(
            Locale::from_accept_language("fr-FR, en;q=0.5, zh;q=0.4"),
            Some(Locale::En)
        );
        assert_eq!(Locale::from_accept_language("de"), None);
    }

    #[test]
    fn prefixes_urls_outside_the_default_language() {
        assert_eq!(Locale::En.url("/content/articles"), "/content/articles");
        assert_eq!(Locale::ZhTw.url("/"), "/zh-TW");
        assert_eq!(
            Locale::ZhTw.url("/content/articles/hello"),
            "/zh-TW/content/articles/hello"
        );
    }
}
