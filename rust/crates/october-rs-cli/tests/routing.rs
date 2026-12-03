//! F04 contract: page routing over HTTP, startup report, `october-rs routes`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use support::*;

fn write(dir: &Path, relative: &str, text: &str) {
    let path = dir.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn page(url: &str) -> String {
    format!("url = \"{url}\"\ntitle = \"x\"\n==\n<p>x</p>\n")
}

fn routing_workspace(with_404: bool) -> tempfile::TempDir {
    let dir = workspace();
    let theme = dir.path().join("themes/demo");
    write(&theme, "pages/home.htm", &page("/"));
    write(&theme, "pages/blog.htm", &page("/blog/:page?1"));
    write(&theme, "pages/blog/post.htm", &page("/blog/post/:slug"));
    write(
        &theme,
        "pages/archive.htm",
        &page("/archive/:year|^[0-9]{4}$"),
    );
    write(&theme, "pages/docs.htm", &page("/docs/:path*/edit"));
    write(
        &theme,
        "pages/twin.htm",
        "title = \"twin\"\nurl = \"/blog/post/:name\"\n==\n",
    );
    if with_404 {
        write(&theme, "pages/not-found.htm", &page("/404"));
    }
    dir
}

#[test]
fn parity_cases_match_pages_and_parameters() {
    let dir = routing_workspace(true);
    let port = free_port();
    let _server = serve(dir.path(), port);
    let cases = [
        ("/", 200, "page: pages/home.htm\nurl: /\n"),
        (
            "/blog",
            200,
            "page: pages/blog.htm\nurl: /blog/:page?1\nparam page: 1\n",
        ),
        (
            "/BLOG/3/",
            200,
            "page: pages/blog.htm\nurl: /blog/:page?1\nparam page: 3\n",
        ),
        (
            "/blog/post/hello",
            200,
            "page: pages/blog/post.htm\nurl: /blog/post/:slug\nparam slug: hello\n",
        ),
        (
            "/archive/2024",
            200,
            "page: pages/archive.htm\nurl: /archive/:year|^[0-9]{4}$\nparam year: 2024\n",
        ),
        (
            "/docs/a/b/edit",
            200,
            "page: pages/docs.htm\nurl: /docs/:path*/edit\nparam path: a/b\n",
        ),
        ("/archive/24", 404, "page: pages/not-found.htm\nurl: /404\n"),
        ("/nope", 404, "page: pages/not-found.htm\nurl: /404\n"),
    ];
    for (path, status, body) in cases {
        let (got_status, _, got_body) = get(port, path);
        assert_eq!((got_status, got_body.as_str()), (status, body), "{path}");
    }
}

#[test]
fn without_a_404_page_the_answer_is_plain() {
    let dir = routing_workspace(false);
    let port = free_port();
    let _server = serve(dir.path(), port);
    let (status, headers, body) = get(port, "/nope");
    assert_eq!((status, body.as_str()), (404, "Page not found"));
    assert!(headers.contains("text/plain"), "{headers}");
}

#[test]
fn new_pages_route_without_restart() {
    let dir = routing_workspace(false);
    let port = free_port();
    let _server = serve(dir.path(), port);
    assert_eq!(get(port, "/fresh").0, 404);
    write(
        &dir.path().join("themes/demo"),
        "pages/fresh.htm",
        &page("/fresh"),
    );
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(get(port, "/fresh").0, 200);
    std::fs::remove_file(dir.path().join("themes/demo/pages/fresh.htm")).unwrap();
    std::thread::sleep(Duration::from_millis(1300));
    assert_eq!(get(port, "/fresh").0, 404);
}

#[test]
fn conflicts_are_reported_at_startup_and_by_routes() {
    let dir = routing_workspace(false);
    write(
        &dir.path().join("themes/demo"),
        "pages/bad.htm",
        &page("blog"),
    );
    let port = free_port();
    let mut child = command(dir.path())
        .env("SERVER_PORT", port.to_string())
        .env("APP_URL", format!("http://127.0.0.1:{port}"))
        .env("DATABASE_URL", sqlite_url(dir.path()))
        .arg("serve")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(started.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        get(port, "/blog/post/x")
            .2
            .starts_with("page: pages/blog/post.htm\n")
    );
    child.kill().unwrap();
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    child.wait().unwrap();
    let conflict = "route conflict: pages/blog/post.htm:1 (`/blog/post/:slug`) and pages/twin.htm:2 (`/blog/post/:name`) match the same paths; pages/blog/post.htm is used";
    assert!(
        stderr.contains(&format!("october-rs: {conflict}")),
        "{stderr}"
    );
    assert!(stderr.contains("october-rs: route error: pages/bad.htm:1: invalid url `blog`: a page URL must start with `/`"), "{stderr}");

    let output = run(command(dir.path()).arg("routes"));
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines[0].starts_with("PAGE") && lines[0].contains("URL") && lines[0].contains("PARAMETERS"),
        "{stdout}"
    );
    assert!(stdout.contains("pages/blog.htm:1"), "{stdout}");
    assert!(stdout.contains("page (optional, default 1)"), "{stdout}");
    assert!(stdout.contains("year (matches ^[0-9]{4}$)"), "{stdout}");
    assert!(stdout.contains("path (wildcard)"), "{stdout}");
    assert!(stdout.contains("6 routes"), "{stdout}");
    assert!(stdout.contains(conflict), "{stdout}");
}
