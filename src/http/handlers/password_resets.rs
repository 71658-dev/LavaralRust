use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::view::View;

use crate::http::handlers::sessions;
use crate::models::{AuditLog, User};

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::auth::page(reset_password)]
pub async fn edit(Params(token): Params<String>, Query(ResetLink { email }): Query<ResetLink>) -> View {
    view("auth.reset-password", data! { token, email })
}

pub async fn update(passwords: Passwords<User>, Valid(form): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    let user = passwords.reset(&form.email, &form.token, &form.password).await?;
    AuditLog::record(Some(user.id), "password.reset", None, None, None).await?;

    Ok(redirect!(sessions::create).with("status", "Your password has been reset. Please log in."))
}
