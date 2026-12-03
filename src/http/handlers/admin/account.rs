use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::view::View;

use crate::models::{AuditLog, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed, different(current_password))]
    password: Password,
}

pub async fn show() -> View {
    view("admin.account", ())
}

pub async fn update(auth: Auth<User>, Valid(form): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;
    AuditLog::record(auth.id().await?, "password.changed", None, None, None).await?;

    Ok(Redirect::back().with("status", "Password updated. Your other devices have been logged out."))
}
