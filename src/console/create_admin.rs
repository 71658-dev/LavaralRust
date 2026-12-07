use laravel::console::{Console, command};
use laravel::model::create;

use crate::models::{AuditLog, Role, User};

/// Create an administrator account (there is no public sign-up).
#[command("cms:create-admin")]
async fn create_admin(
    /// The administrator's email address (skips the prompt)
    #[arg(long)]
    email: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let name = console.ask("Name").required(true).await?;
    let email = match email {
        Some(email) => email,
        None => console.ask("Email").required(true).await?,
    }
    .trim()
    .to_lowercase();

    if !email.contains('@') {
        console.error("That doesn't look like an email address.");
        return Err(laravel::Error::msg("invalid email"));
    }

    if User::query().filter(User::email.eq(&email)).exists().await? {
        console.error("A user with that email already exists.");
        return Err(laravel::Error::msg("duplicate email"));
    }

    let password = console
        .password("Password (min 12 chars, upper and lower case, a digit)")
        .required(true)
        .validate(|value: &String| {
            let strong = value.chars().count() >= 12
                && value.len() <= 72
                && value.chars().any(|c| c.is_ascii_lowercase())
                && value.chars().any(|c| c.is_ascii_uppercase())
                && value.chars().any(|c| c.is_ascii_digit());

            if strong {
                Ok(())
            } else {
                Err("Use 12-72 characters with upper and lower case letters and a digit.")
            }
        })
        .await?;

    let user = create!(User {
        name: name.trim(),
        email: &email,
        password: &password,
        role: Role::Admin,
        is_active: true,
        email_verified_at: laravel::now(),
    })
    .await?;

    AuditLog::record(None, "user.created_by_console", Some(("user", user.id)), None, None).await?;
    console.success(format!("Administrator {email} created."));

    Ok(())
}
