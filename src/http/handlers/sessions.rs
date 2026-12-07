use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use laravel::view::View;

use crate::http::handlers::admin::dashboard;
use crate::models::{AuditLog, User};

const FAILED: &str = "These credentials do not match our records.";

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> View {
    view("auth.login", ())
}

pub async fn store(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let ip = login.request().ip().to_string();
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{ip}", login.email);

    rate_limit::check(&key, limit).await??;

    let user = auth.validate(&login.email, &login.password).await?;

    let Some(mut user) = user.filter(|user| user.is_active) else {
        rate_limit::hit(&key, limit).await?;
        AuditLog::record(None, "login.failed", None, Some(ip), Some(login.email.clone())).await?;

        invalid!(email => FAILED);
    };

    rate_limit::clear(&key).await?;
    auth.login(&user).remember(login.remember).await?;
    update!(user {
        last_login_at: laravel::now()
    })
    .await?;
    AuditLog::record(Some(user.id), "login", None, Some(ip), None).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn destroy(auth: Auth<User>, request: Request) -> laravel::Result<Redirect> {
    if let Some(user) = auth.user().await? {
        AuditLog::record(Some(user.id), "logout", None, Some(request.ip().to_string()), None).await?;
    }

    auth.logout().await?;

    Ok(Redirect::to("/login").with("status", "You have been logged out."))
}
