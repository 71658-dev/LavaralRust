use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::admin::{account, content_types, dashboard, entries, media, other_sessions, users};
use crate::http::handlers::{
    forgot_passwords, home, password_resets, published_entries, published_types, sessions,
};
use crate::http::middleware::{ensure_active, ensure_role};
use crate::models::Role;

pub fn routes(route: &mut Router) {
    route.get("/", home::index);
    route.get("/content/{type}", published_types::show);
    route.get("/content/{type}/{slug}", published_entries::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.post("/login", sessions::store).middleware(Throttle::per_minute(20).bucket("login"));
        route.get("/forgot-password", forgot_passwords::create);
        route
            .post("/forgot-password", forgot_passwords::store)
            .middleware(Throttle::per_minute(5).bucket("forgot-password"));
        route.get("/reset-password/{token}", password_resets::edit);
        route
            .post("/reset-password", password_resets::update)
            .middleware(Throttle::per_minute(10).bucket("reset-password"));
    });

    route.post("/logout", sessions::destroy).middleware(Authenticate);

    route.prefix("/admin").middleware((Authenticate, ensure_active)).group(|route| {
        route.get("/", dashboard::show);

        route.get("/account", account::show);
        route.put("/account/password", account::update).middleware(Throttle::per_minute(10).bucket("password"));
        route
            .delete("/account/sessions", other_sessions::destroy)
            .middleware(Throttle::per_minute(10).bucket("other-sessions"));

        route.get("/content-types/{content_type}/entries", entries::index);
        route.get("/content-types/{content_type}/entries/create", entries::create);
        route.post("/content-types/{content_type}/entries", entries::store);
        route.get("/content-types/{content_type}/entries/{entry}/edit", entries::edit);
        route.put("/content-types/{content_type}/entries/{entry}", entries::update);
        route.delete("/content-types/{content_type}/entries/{entry}", entries::destroy);

        route.get("/media", media::index);
        route.post("/media", media::store).middleware(Throttle::per_minute(30).bucket("uploads"));
        route.delete("/media/{media}", media::destroy);

        route.middleware(ensure_role(Role::Admin)).group(|route| {
            route.get("/content-types", content_types::index);
            route.get("/content-types/create", content_types::create);
            route.post("/content-types", content_types::store);
            route.get("/content-types/{content_type}/edit", content_types::edit);
            route.put("/content-types/{content_type}", content_types::update);
            route.delete("/content-types/{content_type}", content_types::destroy);

            route.get("/users", users::index);
            route.get("/users/create", users::create);
            route.post("/users", users::store);
            route.get("/users/{user}/edit", users::edit);
            route.put("/users/{user}", users::update);
        });
    });

    route.fallback(async || laravel::abort(404));
}
