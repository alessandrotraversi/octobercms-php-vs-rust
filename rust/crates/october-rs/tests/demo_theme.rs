//! F10: `themes/demo` renders every page with the expected status, and `compat:check` finds exactly
//! one unsupported file, `pages/legacy.htm`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use october_rs::compat;
use october_rs::component::{MemoryStore, Registry};
use october_rs::render::{Engine, Settings};
use october_rs::routing::Router;
use october_rs::template::Status;
use october_rs::theme::Theme;

fn theme_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../themes/demo")
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    let mut future = std::pin::pin!(future);
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut cx) {
            return value;
        }
    }
}

#[test]
fn every_page_renders_with_its_status() {
    let router = Arc::new(Router::new(Arc::new(Theme::open(&theme_path()).unwrap())));
    let settings = Settings {
        base_url: "https://brook-street.test".to_owned(),
        debug: true,
        environment: "production".to_owned(),
    };
    let engine = Engine::new(router, settings, Arc::new(Registry::builtin()));
    let store = MemoryStore::seed().unwrap();
    for (path, status, marker) in [
        (
            "/",
            200,
            "<h1>Pianos tuned, regulated and rebuilt in our Leeds workshop.</h1>",
        ),
        (
            "/about",
            200,
            "<p>Brook Street Pianos has looked after pianos",
        ),
        ("/blog", 200, "Page 1 of 3"),
        ("/blog/3", 200, "Page 3 of 3"),
        (
            "/blog/post/demo-post-07",
            200,
            "A school piano that survived forty years",
        ),
        ("/contact", 200, "data-request=\"contactForm::onSubmit\""),
        ("/no-such-page", 404, "<h1>This page does not exist</h1>"),
        (
            "/blog/post/no-such-note",
            404,
            "<h1>This page does not exist</h1>",
        ),
        ("/legacy", 200, "<h1>Legacy page</h1>"),
    ] {
        let reply = block_on(engine.reply(path, &store));
        assert_eq!(reply.status, status, "{path}: {}", reply.body);
        assert!(
            reply.body.contains(marker),
            "{path} lacks {marker}: {}",
            reply.body
        );
        assert!(
            reply
                .body
                .contains("<div class=\"keyboard\" aria-hidden=\"true\"></div>"),
            "{path}"
        );
    }
    let home = block_on(engine.reply("/", &store)).body;
    assert!(
        home.contains("<a href=\"https://brook-street.test\" aria-current=\"page\">Home</a>"),
        "{home}"
    );
    assert!(
        !home.contains("<script"),
        "only the contact page loads JavaScript"
    );
    let contact = block_on(engine.reply("/contact", &store)).body;
    assert!(contact.contains("<script src=\"https://brook-street.test/october-rs/larajax/3.1.0/framework-bundle.js\"></script>\n<link rel=\"stylesheet\" property=\"stylesheet\" href=\"https://brook-street.test/october-rs/larajax/3.1.0/framework-extras.css\"></body>"));
}

#[test]
fn compat_check_flags_only_the_legacy_page() {
    let report = compat::check(&theme_path(), &Registry::builtin()).unwrap();
    let unsupported: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.status == Status::Unsupported)
        .collect();
    assert_eq!(unsupported.len(), 1, "{unsupported:?}");
    assert_eq!(
        (
            unsupported[0].file.as_str(),
            unsupported[0].construct.as_str()
        ),
        ("pages/legacy.htm", "php-code")
    );
}
