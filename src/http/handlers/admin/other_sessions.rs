use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;

use crate::models::{AuditLog, User};

#[laravel::input]
#[validate(authenticated, form = "other_sessions")]
pub struct LogoutOtherDevices {
    #[validate(required, current_password)]
    password: Password,
}

pub async fn destroy(auth: Auth<User>, Valid(form): Valid<LogoutOtherDevices>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;
    AuditLog::record(auth.id().await?, "logout.other_devices", None, None, None).await?;

    Ok(Redirect::back().with("status", "You're logged out on your other devices."))
}
