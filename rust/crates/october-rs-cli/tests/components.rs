//! F07 contract: components over HTTP against the seeded database.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use support::*;

fn write(dir: &Path, relative: &str, text: &str) {
    let path = dir.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A blog theme over a migrated and seeded SQLite database.
fn blog_workspace() -> tempfile::TempDir {
    let dir = workspace();
    let theme = dir.path().join("themes/demo");
    write(
        &theme,
        "pages/blog.htm",
        "url = \"/blog/:page?1\"\n\n[blogPosts]\npostsPerPage = 10\npageNumber = \"{{ :page }}\"\n==\n{% component \"blogPosts\" %}\n",
    );
    write(
        &theme,
        "pages/blog/post.htm",
        "url = \"/blog/post/:slug\"\n\n[blogPost]\nslug = \"{{ :slug }}\"\n==\n{% component \"blogPost\" %}\n",
    );
    write(
        &theme,
        "pages/404.htm",
        "url = \"/404\"\n==\n<h1>Not found</h1>\n",
    );
    write(
        &theme,
        "pages/broken.htm",
        "url = \"/broken\"\n\n[blogPosts]\npostsPerPage = 51\n==\nx\n",
    );
    let database = sqlite_url(dir.path());
    for args in [["migrate", "--force"], ["db:seed", "--force"]] {
        let output = run(command(dir.path())
            .env("DATABASE_URL", &database)
            .args(args));
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    dir
}

fn slugs(body: &str) -> Vec<String> {
    body.split("/blog/post/")
        .skip(1)
        .filter_map(|r| r.split('"').next().map(str::to_owned))
        .collect()
}

fn newest(range: std::ops::RangeInclusive<i32>) -> Vec<String> {
    range.rev().map(|n| format!("demo-post-{n:02}")).collect()
}

#[test]
fn blog_pages_post_and_404_from_the_database() {
    let dir = blog_workspace();
    let port = free_port();
    let log = dir.path().join("stderr.log");
    let child = command(dir.path())
        .env("SERVER_PORT", port.to_string())
        .env("APP_URL", format!("http://127.0.0.1:{port}"))
        .env("DATABASE_URL", sqlite_url(dir.path()))
        .arg("serve")
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let _server = Server(child);
    let started = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(started.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(100));
    }
    let (status, _, body) = get(port, "/blog");
    assert_eq!(status, 200);
    assert_eq!(slugs(&body), newest(16..=25));
    assert!(
        body.contains(&format!("href=\"http://127.0.0.1:{port}/blog/2\">Older")),
        "{body}"
    );
    assert_eq!(slugs(&get(port, "/blog/2").2), newest(6..=15));
    assert_eq!(slugs(&get(port, "/blog/3").2), newest(1..=5));
    let (status, _, body) = get(port, "/blog/4");
    assert_eq!(status, 200);
    assert!(
        body.contains("No posts found.") && body.contains("Page 4 of 3"),
        "{body}"
    );
    let (status, _, body) = get(port, "/blog/post/demo-post-07");
    assert_eq!(status, 200);
    assert!(
        body.contains("<h1 class=\"post__title\">A school piano that survived forty years</h1>"),
        "{body}"
    );
    assert!(
        body.contains("<p class=\"post__date\">7 January 2026</p>"),
        "{body}"
    );
    let (status, _, body) = get(port, "/blog/post/a-post-that-does-not-exist");
    assert_eq!((status, body.as_str()), (404, "<h1>Not found</h1>\n"));
    assert_eq!(get(port, "/broken").0, 500);
    let stderr = std::fs::read_to_string(&log).unwrap();
    assert!(
        stderr.contains("october-rs: component error: pages/broken.htm:4: postsPerPage must be an integer from 1 to 50, found `51`"),
        "{stderr}"
    );
}
