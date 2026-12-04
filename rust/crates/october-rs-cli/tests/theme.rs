//! F02 contract: theme assets over HTTP, path safety, `theme:inspect`, startup scan.

// Test helpers may panic: a failed setup is a failed test.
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

/// A workspace whose `themes/demo` holds one asset, a valid page and a page with a syntax error.
fn theme_workspace() -> tempfile::TempDir {
    let dir = workspace();
    let theme = dir.path().join("themes/demo");
    write(&theme, "assets/css/site.css", "body{color:red}");
    write(
        &theme,
        "pages/home.htm",
        "url = \"/\"\ntitle = \"Home\"\n\n[blogPosts posts]\npostsPerPage = 10\npageNumber = {{ :page }}\n==\n<?php\nfunction onStart() {}\n?>\n==\n<h1>{{ title }}</h1>\n",
    );
    write(
        &theme,
        "pages/blog.htm",
        "url = \"/blog\"\ntitle blog\n==\n<p></p>\n",
    );
    write(dir.path(), "secret.txt", "secret");
    dir
}

#[test]
fn asset_is_served_with_its_content_type() {
    let dir = theme_workspace();
    let port = free_port();
    let _server = serve(dir.path(), port);
    let (status, headers, body) = get(port, "/themes/demo/assets/css/site.css");
    assert_eq!(status, 200);
    assert!(headers.contains("content-type: text/css"), "{headers}");
    assert_eq!(body, "body{color:red}");
    assert_eq!(get(port, "/themes/demo/assets/css/missing.css").0, 404);
    assert_eq!(get(port, "/themes/other/assets/css/site.css").0, 404);
}

#[test]
fn traversal_attempts_return_404() {
    let dir = theme_workspace();
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        dir.path().join("secret.txt"),
        dir.path().join("themes/demo/assets/leak.txt"),
    )
    .unwrap();
    let port = free_port();
    let _server = serve(dir.path(), port);
    for path in [
        "/themes/demo/assets/../pages/home.htm",
        "/themes/demo/assets/..%2fpages%2fhome.htm",
        "/themes/demo/assets/%2e%2e/%2e%2e/secret.txt",
        "/themes/demo/assets//etc/passwd",
        "/themes/demo/assets/leak.txt",
    ] {
        let (status, _, body) = get(port, path);
        assert_eq!(status, 404, "{path}");
        assert!(
            !body.contains("secret") && !body.contains("url ="),
            "{path} leaked: {body}"
        );
    }
}

#[test]
fn security_events_are_logged() {
    let dir = theme_workspace();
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
    assert_eq!(
        get(port, "/themes/demo/assets/..%2fpages%2fhome.htm").0,
        404
    );
    std::thread::sleep(Duration::from_millis(300));
    child.kill().unwrap();
    let mut stdout = String::new();
    let mut stderr = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut stdout)
        .unwrap();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    child.wait().unwrap();
    let all = format!("{stdout}{stderr}");
    assert!(
        all.contains("refused asset path outside the theme"),
        "{all}"
    );
    assert!(all.contains("requested=../pages/home.htm"), "{all}");
    // The startup scan reports the broken page and the server still starts.
    assert!(
        stderr.contains("october-rs: theme error: pages/blog.htm:2: expected `key = value` or `[section]`, found `title blog`"),
        "{stderr}"
    );
    assert!(
        stdout.contains("theme demo loaded: 1 templates, 1 with errors"),
        "{stdout}"
    );
}

#[test]
fn inspect_prints_sections_with_line_numbers() {
    let dir = theme_workspace();
    let output = run(command(dir.path()).args(["theme:inspect", "themes/demo/pages/home.htm"]));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["kind"], "page");
    assert_eq!(json["path"], "pages/home.htm");
    assert_eq!(json["settings"][0]["key"], "url");
    assert_eq!(json["settings"][0]["line"], 1);
    assert_eq!(json["settings"][0]["value"]["scalar"]["value"], "/");
    assert_eq!(json["components"][0]["name"], "blogPosts");
    assert_eq!(json["components"][0]["alias"], "posts");
    assert_eq!(json["components"][0]["line"], 4);
    assert_eq!(
        json["components"][0]["entries"][1]["value"]["scalar"]["value"],
        "{{ :page }}"
    );
    assert_eq!(json["code"]["start_line"], 8);
    assert_eq!(json["code"]["end_line"], 10);
    assert_eq!(json["code"]["functions"][0], "onStart");
    assert_eq!(json["markup"]["first_line"], 12);
}

#[test]
fn inspect_reports_syntax_errors() {
    let dir = theme_workspace();
    let output = run(command(dir.path()).args(["theme:inspect", "themes/demo/pages/blog.htm"]));
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(
            "pages/blog.htm:2: expected `key = value` or `[section]`, found `title blog`"
        )
    );
}

#[test]
fn inspect_reports_invalid_utf8_and_size() {
    let dir = theme_workspace();
    let theme = dir.path().join("themes/demo");
    std::fs::write(theme.join("pages/bad.htm"), [b'o', b'k', 0xff]).unwrap();
    write(&theme, "pages/huge.htm", &"x".repeat(1_468_007));
    let bad = run(command(dir.path()).args(["theme:inspect", "themes/demo/pages/bad.htm"]));
    assert_eq!(bad.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("pages/bad.htm: not valid UTF-8 at byte 2")
    );
    let huge = run(command(dir.path()).args(["theme:inspect", "themes/demo/pages/huge.htm"]));
    assert_eq!(huge.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&huge.stderr)
            .contains("pages/huge.htm: 1.4 MB exceeds the 1 MB template limit")
    );
}

#[test]
fn translate_prints_minijinja_and_diagnostics() {
    let dir = theme_workspace();
    write(
        &dir.path().join("themes/demo"),
        "partials/card.htm",
        "title = \"Card\"\n==\n<h2>{{ title }}</h2>\n{% partial \"meta\"\n   post=post %}\n{% spaceless %}x{% endspaceless %}\n",
    );
    let output =
        run(command(dir.path()).args(["template:translate", "themes/demo/partials/card.htm"]));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let expected_source = "<h2>{{ title }}</h2>\n{% with __depth=__depth|default(0) + 1, post=post %}{% include __partial_template(\"meta\", __depth) %}{% endwith \n%}\n{% spaceless %}x{% endspaceless %}\n--- diagnostics (3) ---\n";
    assert!(stdout.starts_with(expected_source), "{stdout}");
    assert!(stdout.contains("partials/card.htm:4:1: supported-with-rewrite partial: `{% partial %}` works on October RS (translated automatically)"), "{stdout}");
    assert!(
        stdout.contains(
            "partials/card.htm:6:1: unsupported spaceless: `{% spaceless %}` is not translated"
        ),
        "{stdout}"
    );
}

#[test]
fn translate_refuses_content_files() {
    let dir = theme_workspace();
    write(
        &dir.path().join("themes/demo"),
        "content/about.htm",
        "<p>{name}</p>",
    );
    let output =
        run(command(dir.path()).args(["template:translate", "themes/demo/content/about.htm"]));
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("content files are not Twig templates")
    );
}
