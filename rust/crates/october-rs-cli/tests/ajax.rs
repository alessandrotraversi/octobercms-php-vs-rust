//! F08 contract: the AJAX endpoint over HTTP, with Laravel Rust's CSRF check and body limit.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use sqlx::Connection;
use support::*;

fn write(dir: &Path, relative: &str, text: &str) {
    let path = dir.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Raw HTTP/1.1 request; returns (status, raw head, body). Header names keep their case.
fn request(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> (u16, String, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).unwrap();
    // A server may answer (413) and close before reading a large body.
    let _ = stream.write_all(body);
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);
    let response = String::from_utf8_lossy(&response).into_owned();
    let (head, body) = response.split_once("\r\n\r\n").unwrap_or((&response, ""));
    let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, head.to_owned(), body.to_owned())
}

/// `name=value` pairs from the `Set-Cookie` headers.
fn cookies(head: &str) -> Vec<(String, String)> {
    head.lines()
        .filter_map(|line| {
            line.strip_prefix("set-cookie: ")
                .or_else(|| line.strip_prefix("Set-Cookie: "))
        })
        .filter_map(|cookie| cookie.split(';').next())
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&value[i + 1..i + 3], 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

struct Site {
    _dir: tempfile::TempDir,
    _server: Server,
    port: u16,
    database: String,
    cookie: String,
    token: String,
}

fn start(debug: bool) -> Site {
    let dir = workspace();
    let theme = dir.path().join("themes/demo");
    write(
        &theme,
        "pages/contact.htm",
        "url = \"/contact\"\n\n[contactForm]\n==\n{% framework extras %}\n{% component \"contactForm\" %}\n",
    );
    write(
        &theme,
        "partials/contact/result.htm",
        "<p class=\"contact-result\">Thanks, {{ name }}!</p>\n",
    );
    let database = sqlite_url(dir.path());
    let migrated = run(command(dir.path())
        .env("DATABASE_URL", &database)
        .args(["migrate", "--force"]));
    assert!(
        migrated.status.success(),
        "{}",
        String::from_utf8_lossy(&migrated.stderr)
    );
    let port = free_port();
    let child = command(dir.path())
        .env("SERVER_PORT", port.to_string())
        .env("APP_URL", format!("http://127.0.0.1:{port}"))
        .env("DATABASE_URL", &database)
        .env("APP_DEBUG", if debug { "true" } else { "false" })
        .arg("serve")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let server = Server(child);
    let started = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(started.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(100));
    }
    let (status, head, body) = request(port, "GET", "/contact", &[], b"");
    assert_eq!(status, 200, "{body}");
    assert!(body.contains(&format!("<script src=\"http://127.0.0.1:{port}/october-rs/larajax/3.1.0/framework-bundle.js\"></script>")), "{body}");
    let jar = cookies(&head);
    let token = jar
        .iter()
        .find(|(name, _)| name == "XSRF-TOKEN")
        .map(|(_, v)| percent_decode(v))
        .expect("XSRF-TOKEN cookie");
    let cookie = jar
        .iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect::<Vec<_>>()
        .join("; ");
    Site {
        _dir: dir,
        _server: server,
        port,
        database,
        cookie,
        token,
    }
}

impl Site {
    fn ajax(&self, handler: &str, body: &str, csrf: bool) -> (u16, String, String) {
        let mut headers = vec![
            ("Cookie", self.cookie.clone()),
            ("X-Requested-With", "XMLHttpRequest".to_owned()),
            ("X-AJAX-HANDLER", handler.to_owned()),
            ("X-AJAX-PARTIALS", "contact/result".to_owned()),
            ("X-AJAX-FLASH", "1".to_owned()),
            (
                "Content-Type",
                "application/x-www-form-urlencoded; charset=UTF-8".to_owned(),
            ),
        ];
        if csrf {
            headers.push(("X-XSRF-TOKEN", self.token.clone()));
        }
        request(self.port, "POST", "/contact", &headers, body.as_bytes())
    }

    fn messages(&self) -> i64 {
        let database = self.database.clone();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async move {
                let mut db = sqlx::AnyConnection::connect(&database).await.unwrap();
                sqlx::query_scalar("SELECT COUNT(*) FROM demo_messages")
                    .fetch_one(&mut db)
                    .await
                    .unwrap()
            })
    }
}

#[test]
fn contact_form_success_validation_and_csrf() {
    sqlx::any::install_default_drivers();
    let site = start(true);
    let (status, head, body) = site.ajax(
        "contactForm::onSubmit",
        "name=Ann&email=ann%40example.com&message=Hello",
        true,
    );
    assert_eq!(status, 200, "{body}");
    assert!(head.to_lowercase().contains("x-ajax-response: 1"), "{head}");
    assert!(
        head.to_lowercase()
            .contains("content-type: application/json"),
        "{head}"
    );
    assert_eq!(
        body,
        r#"{"__ajax":{"ok":true,"severity":"info","message":null,"invalid":[],"ops":[{"op":"partial","name":"contact/result","html":"<p class=\"contact-result\">Thanks, Ann!</p>"},{"op":"flash","level":"success","text":"Thanks, your message was sent."}],"redirect":null}}"#
    );
    assert_eq!(site.messages(), 1);

    let (status, _, body) = site.ajax(
        "contactForm::onSubmit",
        "name=Ann&email=ann%40example.com&message=",
        true,
    );
    assert_eq!(status, 422);
    assert_eq!(
        body,
        r#"{"__ajax":{"ok":false,"severity":"error","message":"The message field is required.","invalid":{"message":["The message field is required."]},"ops":[],"redirect":null}}"#
    );
    assert_eq!(site.messages(), 1);

    let (status, _, _) = site.ajax(
        "contactForm::onSubmit",
        "name=Ann&email=ann%40example.com&message=Hi",
        false,
    );
    assert_eq!(status, 419, "a request without the CSRF token is rejected");
    assert_eq!(site.messages(), 1);
}

#[test]
fn handler_names_body_limit_and_production_messages() {
    let site = start(false);
    for name in ["onsubmit", "on-Submit", "__construct"] {
        let (status, _, body) = site.ajax(name, "x=1", true);
        assert_eq!(status, 400, "{name}");
        assert!(
            body.contains(r#""message":"Something went wrong. Please try again.""#),
            "{name}: {body}"
        );
    }
    let (status, _, body) = site.ajax("contactForm::onSend", "x=1", true);
    assert_eq!(
        status, 400,
        "unknown handler, as October v4 (fixtures ajax/unknown-handler)"
    );
    assert!(
        !body.contains("onSend"),
        "production does not echo the handler: {body}"
    );
    let big = format!("message={}", "a".repeat(2 * 1024 * 1024));
    let (status, _, _) = site.ajax("contactForm::onSubmit", &big, true);
    assert_eq!(status, 413);
    let (status, head, script) = request(
        site.port,
        "GET",
        "/october-rs/larajax/3.1.0/framework.min.js",
        &[],
        b"",
    );
    assert_eq!(status, 200);
    assert!(
        head.to_lowercase()
            .contains("content-type: text/javascript"),
        "{head}"
    );
    assert_eq!(script.len(), 51_013);
    assert_eq!(
        request(
            site.port,
            "GET",
            "/october-rs/larajax/9.9.9/framework.min.js",
            &[],
            b""
        )
        .0,
        404
    );
    // The names October v4 prints for `{% framework extras %}` (F13 observation).
    let (status, _, bundle) = request(
        site.port,
        "GET",
        "/october-rs/larajax/3.1.0/framework-bundle.js",
        &[],
        b"",
    );
    assert_eq!((status, bundle.len()), (200, 208_909));
    let (status, head, _) = request(
        site.port,
        "GET",
        "/october-rs/larajax/3.1.0/framework-extras.css",
        &[],
        b"",
    );
    assert_eq!(status, 200);
    assert!(
        head.to_lowercase().contains("content-type: text/css"),
        "{head}"
    );
}
