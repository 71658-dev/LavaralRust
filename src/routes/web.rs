use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{CacheHeaders, LimitUploads, Throttle, Timeout};
use laravel::prelude::*;
use laravel::rate_limit::Limit;
use laravel::time::ToSpan;

use crate::http::handlers::admin::{
    account, content_types, dashboard, entries, markdown_previews, media, menu_item_positions, menu_items,
    other_sessions, pages, users,
};
use crate::http::handlers::{
    forgot_passwords, home, locale, password_resets, published_entries, published_pages, published_types, sessions,
    sitemaps,
};
use crate::http::middleware::{ensure_active, ensure_role, public_locale};
use crate::models::Role;
use crate::support::i18n::Locale;

pub fn routes(route: &mut Router) {
    for locale in Locale::ALL {
        let prefix = if locale == Locale::DEFAULT {
            String::new()
        } else {
            format!("/{}", locale.code())
        };

        route.prefix(&prefix).middleware(public_locale(locale)).group(|route| {
            route.get("/", home::index);
            route.get("/content/{type}", published_types::show);
            route.get("/content/{type}/{slug}", published_entries::show);
            route.get("/pages/{slug}", published_pages::show);
        });
    }

    route.get("/sitemap.xml", sitemaps::show);

    route.put("/locale", locale::update);

    // Sign-in pages and the admin carry tokens and private data, so browsers mustn't keep a copy...
    route
        .middleware((RedirectIfAuthenticated, CacheHeaders::new().no_store()))
        .group(|route| {
            route.get("/login", sessions::create);
            route
                .post("/login", sessions::store)
                .middleware(Throttle::per_minute(20).bucket("login"));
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

    route
        .prefix("/admin")
        .middleware((Authenticate, ensure_active, CacheHeaders::new().no_store()))
        .group(|route| {
            route.get("/", dashboard::show);

            route.get("/account", account::show);
            route
                .put("/account/password", account::update)
                .middleware(Throttle::per_minute(10).bucket("password"));
            route
                .delete("/account/sessions", other_sessions::destroy)
                .middleware(Throttle::per_minute(10).bucket("other-sessions"));

            route.get("/content-types/{content_type}/entries", entries::index);
            route.get("/content-types/{content_type}/entries/create", entries::create);
            route.post("/content-types/{content_type}/entries", entries::store);
            route.get("/content-types/{content_type}/entries/{entry}/edit", entries::edit);
            route.put("/content-types/{content_type}/entries/{entry}", entries::update);
            route.delete("/content-types/{content_type}/entries/{entry}", entries::destroy);

            route
                .post("/markdown-previews", markdown_previews::store)
                .middleware(Throttle::per_minute(120).bucket("markdown-previews"));

            route.get("/media", media::index);
            // Up to 10 files of 20 MB each in one request, above the default 16 MB form limit. That makes each
            // request worth up to 200 MB, so the hourly cap is what bounds how fast one account can fill the disk.
            // Receiving the files counts toward the 30-second default timeout, and 200 MB takes minutes to send
            // over an ordinary connection...
            route.post("/media", media::store).middleware((
                Throttle::per_minute(10).and(Limit::per_hour(30)).bucket("uploads"),
                LimitUploads::megabytes(210),
                Timeout::after(10.minutes()),
            ));
            route.delete("/media/{media}", media::destroy);

            route.middleware(ensure_role(Role::Editor)).group(|route| {
                route.get("/menu-items", menu_items::index);
                route.get("/menu-items/create", menu_items::create);
                route.post("/menu-items", menu_items::store);
                route.get("/menu-items/{menu_item}/edit", menu_items::edit);
                route.put("/menu-items/{menu_item}", menu_items::update);
                route.delete("/menu-items/{menu_item}", menu_items::destroy);
                route.put("/menu-items/{menu_item}/position", menu_item_positions::update);

                route.get("/pages", pages::index);
                route.get("/pages/create", pages::create);
                route.post("/pages", pages::store);
                route.get("/pages/{page}/edit", pages::edit);
                route.put("/pages/{page}", pages::update);
                route.delete("/pages/{page}", pages::destroy);
            });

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
