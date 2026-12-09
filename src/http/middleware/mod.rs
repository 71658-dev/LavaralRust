use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::view;

use crate::models::{AuditLog, MenuItem, Role, User};
use crate::support::i18n::{self, Locale};

/// Adds a nonce-based Content-Security-Policy plus the headers `SecurityHeaders` leaves out...
#[middleware]
pub async fn csp_headers(request: Request, next: Next) -> Response {
    let nonce = laravel::str::random(32);
    view::use_csp_nonce(&nonce);

    let response = next.run(request).await;

    // `blob:` is for the upload dialog's previews of files that haven't been sent yet. Only script on this page
    // can make one, and browsers don't count it as 'self'...
    let csp = format!(
        "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'; style-src 'self' 'nonce-{nonce}'; \
         img-src 'self' data: blob:; font-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; \
         frame-ancestors 'self'"
    );

    let response = response
        .with_header("content-security-policy", csp)
        .with_header("referrer-policy", "strict-origin-when-cross-origin")
        .with_header("permissions-policy", "camera=(), microphone=(), geolocation=()")
        .with_header("cross-origin-opener-policy", "same-origin");

    if laravel::config().app.env.is_production() {
        response.with_header("strict-transport-security", "max-age=31536000; includeSubDomains")
    } else {
        response
    }
}

/// Shares the logged-in user with every view as `auth_user`...
#[middleware]
pub async fn share_user(request: Request, next: Next) -> laravel::Result<Response> {
    let user: Option<User> = request.user().await?;
    view::share("auth_user", user);

    Ok(next.run(request).await)
}

/// Logs out a user whose account was deactivated while they were signed in...
#[middleware]
pub async fn ensure_active(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && !user.is_active
    {
        let ip = Some(request.ip().to_string());
        auth.logout().await?;
        AuditLog::record(Some(user.id), "logout.deactivated", None, ip, None).await?;

        return Ok(Redirect::to("/login")
            .with("status", "Your account has been deactivated.")
            .into_response());
    }

    Ok(next.run(request).await)
}

/// Restricts a route group to one role. Admins pass every role check...
#[middleware]
pub async fn ensure_role(auth: Auth<User>, request: Request, next: Next, role: Role) -> laravel::Result<Response> {
    let allowed = auth
        .user()
        .await?
        .is_some_and(|user| user.is_active && (user.role == role || user.is_admin()));
    laravel::abort_unless(allowed, 403)?;

    Ok(next.run(request).await)
}

/// Runs the request in the reader's preferred language and shares it, with the choices, with every view...
#[middleware]
pub async fn set_locale(request: Request, next: Next) -> Response {
    use_locale(Locale::preferred(&request));

    next.run(request).await
}

/// Runs a public page in the language its URL names, whatever the reader's preference, and shares that
/// language's main menu with the page...
#[middleware]
pub async fn public_locale(request: Request, next: Next, locale: Locale) -> laravel::Result<Response> {
    use_locale(locale);
    view::share("menu", MenuItem::menu(locale).await?);
    view::share("current_path", request.path().to_owned());

    Ok(next.run(request).await)
}

fn use_locale(locale: Locale) {
    laravel::context::add("locale", locale);
    view::share("locale", locale.code());
    view::share("locales", i18n::options());
}
