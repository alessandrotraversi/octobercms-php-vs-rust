//! F05 contract: page rendering over HTTP.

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

const LAYOUT: &str = "description = \"Default layout\"
==
<!DOCTYPE html>
<html>
<head>
<title>{{ this.page.title }} | {{ this.theme.name }} | {{ this.layout.description }}</title>
{% styles %}
</head>
<body>
{% page %}
<aside>{% placeholder sidebar default %}<p>No sidebar</p>{% endplaceholder %}</aside>
{% scripts %}
</body>
</html>
";

const HOME: &str = "url = \"/\"
layout = \"default\"
title = \"Home\"
==
<h1>{{ this.page.title }}</h1>
{% put sidebar %}<p>Home sidebar</p>{% endput %}
{% put scripts %}<script src=\"{{ 'assets/js/app.js'|theme }}\"></script>{% endput %}
{% partial \"card\" title=\"<b>Hi</b>\" %}
{% partial \"nested/outer\" n=1 %}
<a href=\"{{ 'blog/post'|page({ slug: 'hello world' }) }}\">post</a>
<img src=\"{{ 'photo.jpg'|media }}\">
{% content \"intro.md\" name=\"Ann\" %}
{% content \"note.htm\" name=\"<Bob>\" %}
{% content \"plain.txt\" %}
{{ '<script>' }}|{{ '<i>raw</i>'|raw }}|{{ this.environment }}
";

const POST: &str = "url = \"/blog/:slug\"
layout = \"default\"
title = \"Post\"
==
<?php
function onStart() { $this['x'] = 1; }
?>
==
<p>{{ this.param.slug }} {{ this.page.id }}</p>
<a href=\"{{ 'blog/post'|page }}\">same</a>
<a href=\"{{ 'blog/post'|page({ slug: 'other' }) }}\">other</a>
";

/// A theme exercising layouts, placeholders, partials, content, filters and globals.
fn render_workspace() -> tempfile::TempDir {
    let dir = workspace();
    let theme = dir.path().join("themes/demo");
    write(&theme, "layouts/default.htm", LAYOUT);
    write(&theme, "pages/home.htm", HOME);
    write(&theme, "pages/blog/post.htm", POST);
    write(
        &theme,
        "partials/card.htm",
        "<div class=\"card\">{{ title }}</div>\n",
    );
    write(
        &theme,
        "partials/nested/outer.htm",
        "<section>{% partial \"nested/inner\" n=n + 1 %}</section>\n",
    );
    write(&theme, "partials/nested/inner.htm", "<span>{{ n }}</span>");
    write(&theme, "content/intro.md", "# Hello {name}\n");
    write(&theme, "content/note.htm", "<p>Note for {name}</p>");
    write(&theme, "content/plain.txt", "a < b");
    // Error cases.
    write(
        &theme,
        "pages/missing-partial.htm",
        "url = \"/missing-partial\"\n==\n<p>ok</p>\n<p>before</p>\n{% partial \"blog/card\" %}\n<p>after</p>\n<p>end</p>\n",
    );
    write(
        &theme,
        "pages/missing-layout.htm",
        "url = \"/missing-layout\"\nlayout = \"main\"\n==\nx",
    );
    write(
        &theme,
        "pages/loop.htm",
        "url = \"/loop\"\n==\n{% partial \"loop\" %}",
    );
    write(&theme, "partials/loop.htm", "{% partial \"loop\" %}");
    write(
        &theme,
        "pages/bad-link.htm",
        "url = \"/bad-link\"\n==\n{% partial \"post-card\" %}",
    );
    write(
        &theme,
        "partials/post-card.htm",
        "<div>\n\n\n\n\n<a href=\"{{ 'blog/post'|page }}\">x</a>\n</div>\n",
    );
    dir
}

struct Running {
    _server: Server,
    port: u16,
    log: std::path::PathBuf,
}

/// Starts the server with `APP_DEBUG` on or off; stderr goes to a file for log assertions.
fn start(dir: &Path, debug: bool) -> Running {
    let port = free_port();
    let log = dir.join("stderr.log");
    let child = command(dir)
        .env("SERVER_PORT", port.to_string())
        .env("APP_URL", format!("http://127.0.0.1:{port}"))
        .env("DATABASE_URL", sqlite_url(dir))
        .env("APP_DEBUG", if debug { "true" } else { "false" })
        .arg("serve")
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "server did not start"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    Running {
        _server: Server(child),
        port,
        log,
    }
}

fn expected_home(port: u16) -> String {
    format!(
        "<!DOCTYPE html>
<html>
<head>
<title>Home | demo | Default layout</title>
</head>
<body>
<h1>Home</h1>
<div class=\"card\">&lt;b&gt;Hi&lt;/b&gt;</div>
<section><span>2</span></section>
<a href=\"http://127.0.0.1:{port}/blog/hello%20world\">post</a>
<img src=\"http://127.0.0.1:{port}/storage/app/media/photo.jpg\">
<h1>Hello Ann</h1>
<p>Note for &lt;Bob&gt;</p>a &lt; b&lt;script&gt;|<i>raw</i>|production
<aside><p>Home sidebar</p></aside>
<script src=\"http://127.0.0.1:{port}/themes/demo/assets/js/app.js\"></script></body>
</html>
"
    )
}

#[test]
fn page_renders_inside_its_layout() {
    let dir = render_workspace();
    let server = start(dir.path(), false);
    let (status, headers, body) = get(server.port, "/");
    assert_eq!(status, 200);
    assert!(headers.contains("content-type: text/html"), "{headers}");
    assert_eq!(body, expected_home(server.port));
}

#[test]
fn params_page_filter_and_default_placeholder() {
    let dir = render_workspace();
    let server = start(dir.path(), false);
    let (status, _, body) = get(server.port, "/blog/my-post");
    assert_eq!(status, 200);
    let port = server.port;
    assert!(body.contains("<p>my-post blog-post</p>\n"), "{body}");
    // `|page` reuses the current page's parameters unless others are given.
    assert!(
        body.contains(&format!(
            "<a href=\"http://127.0.0.1:{port}/blog/my-post\">same</a>"
        )),
        "{body}"
    );
    assert!(
        body.contains(&format!(
            "<a href=\"http://127.0.0.1:{port}/blog/other\">other</a>"
        )),
        "{body}"
    );
    assert!(body.contains("<aside><p>No sidebar</p></aside>"), "{body}");
}

#[test]
fn code_sections_warn_once_per_file() {
    let dir = render_workspace();
    let server = start(dir.path(), false);
    for path in ["/blog/a", "/blog/b", "/blog/c"] {
        assert_eq!(get(server.port, path).0, 200);
    }
    let log = std::fs::read_to_string(&server.log).unwrap();
    let warnings = log.matches("the PHP code section is skipped").count();
    assert_eq!(warnings, 1, "{log}");
    assert!(log.contains("file=pages/blog/post.htm"), "{log}");
}

#[test]
fn edited_partial_shows_on_next_request() {
    let dir = render_workspace();
    let server = start(dir.path(), false);
    assert!(get(server.port, "/").2.contains("<div class=\"card\">"));
    write(
        &dir.path().join("themes/demo"),
        "partials/card.htm",
        "<div class=\"edited\">{{ title }}</div>\n",
    );
    std::thread::sleep(Duration::from_millis(600));
    assert!(
        get(server.port, "/")
            .2
            .contains("<div class=\"edited\">&lt;b&gt;Hi&lt;/b&gt;</div>")
    );
}

#[test]
fn debug_errors_show_file_line_and_excerpt() {
    let dir = render_workspace();
    let server = start(dir.path(), true);
    let (status, headers, body) = get(server.port, "/missing-partial");
    assert_eq!(status, 500);
    assert!(headers.contains("x-request-id: "), "{headers}");
    assert!(
        body.contains("partial &quot;blog/card&quot; not found in themes/demo/partials (from pages/missing-partial.htm:5)"),
        "{body}"
    );
    assert!(
        body.contains("<p class=\"location\">pages/missing-partial.htm:5</p>"),
        "{body}"
    );
    let excerpt = "<pre class=\"excerpt\">     3 | &lt;p&gt;ok&lt;/p&gt;\n     4 | &lt;p&gt;before&lt;/p&gt;\n&gt;    5 | {% partial &quot;blog/card&quot; %}\n     6 | &lt;p&gt;after&lt;/p&gt;\n     7 | &lt;p&gt;end&lt;/p&gt;</pre>";
    assert!(body.contains(excerpt), "{body}");

    let (_, _, body) = get(server.port, "/missing-layout");
    assert!(
        body.contains("layout &quot;main&quot; not found (from pages/missing-layout.htm:2)"),
        "{body}"
    );
    let (_, _, body) = get(server.port, "/loop");
    assert!(
        body.contains("partial nesting deeper than 32 (possible recursion) at partials/loop.htm:1"),
        "{body}"
    );
    let (_, _, body) = get(server.port, "/bad-link");
    assert!(
        body.contains("page &quot;blog/post&quot; needs parameter &quot;slug&quot; (from partials/post-card.htm:6)"),
        "{body}"
    );
}

#[test]
fn production_errors_hide_details() {
    let dir = render_workspace();
    let server = start(dir.path(), false);
    for path in ["/missing-partial", "/missing-layout", "/loop", "/bad-link"] {
        let (status, headers, body) = get(server.port, path);
        assert_eq!(status, 500, "{path}");
        let id = headers
            .lines()
            .find_map(|line| line.strip_prefix("x-request-id: "))
            .unwrap()
            .trim()
            .to_owned();
        assert!(
            body.contains(&format!("Request ID: <code>{id}</code>")),
            "{body}"
        );
        for leak in [
            ".htm", "partials", "pages/", "themes/", "{%", "excerpt", "/home/", "/tmp/", "panicked",
        ] {
            assert!(
                !body.contains(leak),
                "{path}: production body leaks `{leak}`: {body}"
            );
        }
        let log = std::fs::read_to_string(&server.log).unwrap();
        assert!(log.contains(&format!("request_id={id}")), "{log}");
    }
}
