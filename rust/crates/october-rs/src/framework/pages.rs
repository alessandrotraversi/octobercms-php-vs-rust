//! The fallback route: every request no other route took goes to the October RS page router
//! (F04, ADR 0007). Until F05 renders pages, a matched page answers with a plain-text summary.

use laravel::prelude::*;

use super::routes::PLACEHOLDER_BODY;
use crate::routing::Match;

pub const NOT_FOUND_BODY: &str = "Page not found";

pub async fn page(request: Request) -> Response {
    let Some(router) = super::theme::router() else {
        return (StatusCode::NOT_FOUND, NOT_FOUND_BODY).into_response();
    };
    let path = request.path().to_owned();
    let (table, found) = router.find(&path);
    if let Some(found) = found {
        return (StatusCode::OK, summary(&found)).into_response();
    }
    if let Some(route) = table.not_found_page() {
        let found = Match {
            page: route.page.clone(),
            file: route.file.clone(),
            url: route.pattern.source.clone(),
            params: Vec::new(),
        };
        return (StatusCode::NOT_FOUND, summary(&found)).into_response();
    }
    // F01 behavior for a theme without pages (the placeholder theme until F10).
    if path == "/" && table.routes.is_empty() {
        return (StatusCode::OK, PLACEHOLDER_BODY).into_response();
    }
    (StatusCode::NOT_FOUND, NOT_FOUND_BODY).into_response()
}

/// `page: pages/blog/post.htm` / `url: /blog/post/:slug` / `param slug: hello` (until F05).
fn summary(found: &Match) -> String {
    let mut text = format!("page: {}\nurl: {}\n", found.file, found.url);
    for (name, value) in &found.params {
        text.push_str(&format!(
            "param {name}: {}\n",
            value.as_deref().unwrap_or("")
        ));
    }
    text
}
