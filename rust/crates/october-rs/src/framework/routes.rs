//! HTTP routes: theme assets, and the page router as fallback route (ADR 0007).

use laravel::http::middleware::LimitBody;
use laravel::prelude::*;

pub fn web(route: &mut Router) {
    route.get("/themes/{theme}/assets/{*path}", super::theme::asset);
    route.get("/october-rs/larajax/{version}/{file}", super::pages::client);
    // Pages and AJAX handlers; AJAX bodies over 1 MB get 413 before anything parses them.
    route
        .fallback(super::pages::page)
        .middleware(LimitBody::bytes(1_048_576));
}
