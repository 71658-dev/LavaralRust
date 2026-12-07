use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_login_page_renders(app: Application) {
    app.get("/login").await.assert_ok().assert_see("Log in");
}

#[laravel::test]
async fn users_can_log_in_and_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "editor@example.com", password: "Correct-horse-1" }).await?;

    let response = app
        .post("/login")
        .form([("email", "Editor@Example.com"), ("password", "Correct-horse-1")])
        .await;
    response.assert_redirect_to("/admin").assert_authenticated_as(&user);

    app.get("/admin")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_see("Log out");

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.assert_database_has("audit_logs", json!({ "user_id": user.id, "action": "login" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn a_wrong_password_gets_a_generic_error(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "a@example.com", password: "Correct-horse-1" }).await?;

    app.post("/login")
        .form([("email", "a@example.com"), ("password", "wrong")])
        .await
        .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
        .assert_guest();

    app.assert_database_has("audit_logs", json!({ "action": "login.failed" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn deactivated_users_cannot_log_in(app: Application) -> laravel::Result<()> {
    create!(User::factory().inactive() { email: "gone@example.com", password: "Correct-horse-1" }).await?;

    app.post("/login")
        .form([("email", "gone@example.com"), ("password", "Correct-horse-1")])
        .await
        .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
        .assert_guest();
    Ok(())
}

#[laravel::test]
async fn login_is_throttled_after_five_failures(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "t@example.com", password: "Correct-horse-1" }).await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", "t@example.com"), ("password", "nope")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", "t@example.com"), ("password", "Correct-horse-1")])
        .await
        .assert_too_many_requests()
        .assert_guest();

    app.travel(2.minutes());

    app.post("/login")
        .form([("email", "t@example.com"), ("password", "Correct-horse-1")])
        .await
        .assert_redirect_to("/admin");
    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/admin").await.assert_redirect_to("/login");
    app.get("/admin/content-types").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_user_deactivated_mid_session_is_logged_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().inactive().create().await?;

    app.get("/admin")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login")
        .assert_guest();
    Ok(())
}

#[laravel::test]
async fn cross_site_posts_without_a_token_are_rejected(app: Application) {
    app.post("/login")
        .header("sec-fetch-site", "cross-site")
        .form([("email", "x@example.com"), ("password", "x")])
        .await
        .assert_status(419);
}

#[laravel::test]
async fn logout_must_be_a_post(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let status = app.get("/logout").acting_as(&user).await.status();
    assert!(status == 404 || status == 405, "GET /logout returned {status}");
    Ok(())
}

#[laravel::test]
async fn users_can_change_their_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "Correct-horse-1" }).await?;

    app.put("/admin/account/password")
        .acting_as(&user)
        .form([
            ("current_password", "Correct-horse-1"),
            ("password", "Battery-staple-22"),
            ("password_confirmation", "Battery-staple-22"),
        ])
        .await
        .assert_valid(&[])
        .assert_session_has("status", "Password updated. Your other devices have been logged out.");

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "Battery-staple-22")])
        .await
        .assert_redirect_to("/admin");
    Ok(())
}

#[laravel::test]
async fn weak_new_passwords_are_rejected(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "Correct-horse-1" }).await?;

    app.put("/admin/account/password")
        .acting_as(&user)
        .form([
            ("current_password", "Correct-horse-1"),
            ("password", "short"),
            ("password_confirmation", "short"),
        ])
        .await
        .assert_invalid(&["password"]);
    Ok(())
}

#[laravel::test]
async fn reset_links_do_not_reveal_whether_an_account_exists(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "known@example.com" }).await?;
    let message = "If that email has an account, we've sent it a reset link.";

    app.post("/forgot-password")
        .form([("email", "known@example.com")])
        .await
        .assert_session_has("status", message);
    app.post("/forgot-password")
        .form([("email", "nobody@example.com")])
        .await
        .assert_session_has("status", message);
    Ok(())
}

#[laravel::test]
async fn responses_carry_security_headers(app: Application) {
    app.get("/login")
        .await
        .assert_header_present("content-security-policy")
        .assert_header_contains("content-security-policy", "img-src 'self' data: blob:")
        .assert_header("x-frame-options", "SAMEORIGIN")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("referrer-policy", "strict-origin-when-cross-origin");
}

#[laravel::test]
async fn private_pages_are_never_cached(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_header_contains("cache-control", "no-store");
    app.get("/reset-password/a-token?email=someone%40example.com")
        .await
        .assert_ok()
        .assert_header_contains("cache-control", "no-store");
    Ok(())
}

#[laravel::test]
async fn admins_change_their_own_password_on_their_account_page(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let author = User::factory().create().await?;
    let password = "Brand-new-pass-1";
    let changes = |user: &User, role| {
        [
            ("name", user.name.clone()),
            ("email", user.email.clone()),
            ("role", String::from(role)),
            ("is_active", "1".into()),
            ("password", password.into()),
            ("password_confirmation", password.into()),
        ]
    };

    app.get(format!("/admin/users/{}/edit", admin.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_see("Change your own password on your account page.");
    app.put(format!("/admin/users/{}", admin.id))
        .acting_as(&admin)
        .form(changes(&admin, "admin"))
        .await
        .assert_invalid(&["password"]);

    app.put(format!("/admin/users/{}", author.id))
        .acting_as(&admin)
        .form(changes(&author, "author"))
        .await
        .assert_valid(&[])
        .assert_redirect();
    app.post("/login")
        .form([("email", author.email.as_str()), ("password", password)])
        .await
        .assert_redirect_to("/admin");
    Ok(())
}
