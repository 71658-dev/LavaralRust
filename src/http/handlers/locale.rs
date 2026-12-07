use laravel::prelude::*;

use crate::support::i18n::Locale;

#[laravel::input]
#[validate(anyone)]
pub struct LocaleForm {
    locale: Locale,
    #[validate(max_length(2000))]
    to: Option<String>,
}

/// Saves the reader's language and returns them to the page they were on, in that language...
pub async fn update(session: Session, Valid(form): Valid<LocaleForm>) -> Redirect {
    session.put("locale", form.locale);

    match form.to.filter(|to| is_local_path(to)) {
        Some(to) => Redirect::to(to),
        None => Redirect::back(),
    }
}

/// Browsers drop tabs and newlines inside a URL and read `\` as `/`, so `/<tab>/evil.example` and
/// `/\evil.example` would both leave the site. A real path here is plain printable ASCII...
fn is_local_path(path: &str) -> bool {
    path.starts_with('/') && !path.starts_with("//") && path.chars().all(|c| c.is_ascii_graphic() && c != '\\')
}
