use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::Throttle;
use laravel::validation::PasswordRule;
use laravel::{Application, model};

use crate::http::middleware::{csp_headers, set_locale, share_user};
use crate::models::User;
use crate::routes;
use crate::support::i18n;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_services(|app| {
            app.instance(PasswordRule::min(12).letters().mixed_case().numbers());
        })
        .with_views(|views, _| {
            views.minijinja(i18n::register);
        })
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                // Ahead of `StartSession`, which saves a session row for every response, so one address
                // flooding the site gets turned away before each of its requests writes one...
                web.prepend(Throttle::per_minute(120).bucket("web"));
                web.append(csp_headers).append(share_user).append(set_locale);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
