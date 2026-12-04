//! HTTP routes: theme assets, and the page router as fallback route (ADR 0007).

use laravel::prelude::*;

pub fn web(route: &mut Router) {
    route.get("/themes/{theme}/assets/{*path}", super::theme::asset);
    route.fallback(super::pages::page);
}
