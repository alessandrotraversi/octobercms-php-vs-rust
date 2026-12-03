//! HTTP routes: theme assets, and the page router as fallback route (ADR 0007).

use laravel::prelude::*;

/// What `/` answers while the theme has no pages (F01).
pub const PLACEHOLDER_BODY: &str = "October RS is running";

pub fn web(route: &mut Router) {
    route.get("/themes/{theme}/assets/{*path}", super::theme::asset);
    route.fallback(super::pages::page);
}
