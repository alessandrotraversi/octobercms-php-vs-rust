//! HTTP routes. `GET /` is a placeholder until F05 renders the theme (F04 replaces it with the
//! page router as fallback route, ADR 0007).

use laravel::prelude::*;

pub const PLACEHOLDER_BODY: &str = "October RS is running";

async fn home() -> &'static str {
    PLACEHOLDER_BODY
}

pub fn web(route: &mut Router) {
    route.get("/", home);
    route.get("/themes/{theme}/assets/{*path}", super::theme::asset);
}
