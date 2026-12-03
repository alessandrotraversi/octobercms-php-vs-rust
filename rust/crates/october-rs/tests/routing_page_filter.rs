//! F04: `|page` URL generation through the router (F05 registers the same filter on the theme
//! environment and prefixes `APP_URL`), and the 1,000-page matching benchmark.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use minijinja::value::Value;
use minijinja::{Environment, Error, ErrorKind, context};
use october_rs::routing::{PageEntry, Table};

fn entry(page: &str, url: &str) -> PageEntry {
    PageEntry {
        file: format!("pages/{page}.htm"),
        page: page.to_owned(),
        line: 1,
        url: Some(url.to_owned()),
    }
}

#[test]
fn page_filter_builds_urls() {
    let table = Arc::new(Table::build(
        vec![
            entry("blog/post", "/blog/post/:slug"),
            entry("blog", "/blog/:page?1"),
        ],
        Vec::new(),
    ));
    let mut env = Environment::new();
    let routes = Arc::clone(&table);
    env.add_filter("page", move |name: String, params: Option<Value>| {
        let mut map = BTreeMap::new();
        if let Some(params) = params {
            for key in params.try_iter()? {
                map.insert(key.to_string(), params.get_item(&key)?.to_string());
            }
        }
        routes
            .url(&name, &map, None)
            .map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))
    });
    let render = |source: &str| env.render_str(source, context! {});
    assert_eq!(
        render("{{ 'blog/post'|page({ 'slug': 'hello' }) }}").unwrap(),
        "/blog/post/hello"
    );
    assert_eq!(render("{{ 'blog'|page }}").unwrap(), "/blog");
    let error = render("{{ 'blog/post'|page }}").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("page `blog/post` needs the URL parameter `slug`"),
        "{error}"
    );
}

/// PRD F04: under 20 µs per match with 1,000 pages. Timed only in release builds.
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "timing is meaningful only in release builds"
)]
fn matching_1000_pages_under_20_us() {
    let mut pages = Vec::new();
    for i in 0..900 {
        pages.push(entry(
            &format!("section{i}/post"),
            &format!("/section-{i}/:slug|^[a-z0-9-]+$"),
        ));
    }
    for i in 0..90 {
        pages.push(entry(
            &format!("dyn{i}"),
            &format!("/:lang/area-{i}/:page?1"),
        ));
    }
    for i in 0..10 {
        pages.push(entry(
            &format!("deep{i}"),
            &format!("/docs-{i}/:path*/edit"),
        ));
    }
    let table = Table::build(pages, Vec::new());
    assert!(table.conflicts.is_empty());
    let paths = [
        "/section-899/hello-world",
        "/en/area-89/3",
        "/docs-9/a/b/c/edit",
        "/missing/path/here",
    ];
    for path in &paths[..3] {
        assert!(table.find(path).is_some(), "{path}");
    }
    let rounds = 20_000;
    let start = Instant::now();
    for i in 0..rounds {
        std::hint::black_box(table.find(paths[i % paths.len()]));
    }
    let per_match = start.elapsed() / rounds as u32;
    println!("{} pages: {per_match:?} per match", table.routes.len());
    assert!(per_match.as_micros() < 20, "{per_match:?}");
}
