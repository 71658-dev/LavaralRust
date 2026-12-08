use laravel::prelude::*;
use laravel::view::Html;

use crate::support::markdown;

#[laravel::input]
#[validate(authenticated)]
pub struct Preview {
    #[validate(max_length(200_000))]
    markdown: Option<String>,
}

/// Renders Markdown the way the public site will, so the editor's preview shows exactly what readers see.
pub async fn store(Valid(preview): Valid<Preview>) -> Html {
    Html::raw(markdown::to_safe_html(preview.markdown.as_deref().unwrap_or_default()))
}
