use laravel::db;
use laravel::hash::Password;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::view::View;

use crate::models::{AuditLog, Role, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewUser {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    role: Role,
    #[validate(required, password, confirmed)]
    password: Password,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UserChanges {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = route("user")))]
    email: String,
    role: Role,
    #[serde(default)]
    is_active: bool,
    #[validate(password, confirmed)]
    password: Option<Password>,
}

pub async fn index() -> laravel::Result<View> {
    let users = User::query()
        .order_by(User::name.asc())
        .order_by(User::id.asc())
        .paginate(25)
        .await?;

    Ok(view("admin.users.index", data! { users }))
}

pub async fn create() -> View {
    view("admin.users.form", data! { user => None::<User>, roles => Role::ALL })
}

pub async fn store(
    Authenticated(admin): Authenticated<User>,
    Valid(form): Valid<NewUser>,
) -> laravel::Result<Redirect> {
    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
        role: form.role,
        is_active: true,
    })
    .await?;

    AuditLog::record(Some(admin.id), "user.created", Some(("user", user.id)), None, None).await?;

    Ok(Redirect::to("/admin/users").with("status", "User created."))
}

pub async fn edit(user: User) -> View {
    view("admin.users.form", data! { user => Some(user), roles => Role::ALL })
}

pub async fn update(
    mut user: User,
    Authenticated(admin): Authenticated<User>,
    Valid(form): Valid<UserChanges>,
) -> laravel::Result<Redirect> {
    if user.id == admin.id && (form.role != Role::Admin || !form.is_active) {
        invalid!(role => "You can't remove your own admin role or deactivate yourself.");
    }

    // Your account changes a password through `Auth`, which keeps the current session signed in. Saved here, a
    // new password would log the admin out of the session they're using...
    if user.id == admin.id && form.password.is_some() {
        invalid!(password => "Change your own password on your account page.");
    }

    db::transaction(async |_| {
        update!(user {
            name: &form.name,
            email: &form.email,
            role: form.role,
            is_active: form.is_active,
        })
        .await?;

        if let Some(password) = &form.password {
            update!(user { password }).await?;
        }

        Ok(())
    })
    .await?;

    AuditLog::record(Some(admin.id), "user.updated", Some(("user", user.id)), None, None).await?;

    Ok(Redirect::to("/admin/users").with("status", "User saved."))
}
