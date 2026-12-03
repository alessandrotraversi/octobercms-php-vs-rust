//! Spawns the `october-rs` binary (F01 contract: CLI and HTTP items that do not need the scripts).

// Test helpers may panic: a failed setup is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use sqlx::Connection;

const BIN: &str = env!("CARGO_BIN_EXE_october-rs");
const TEST_KEY: &str = "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

fn command(dir: &Path) -> Command {
    let mut command = Command::new(BIN);
    command
        .current_dir(dir)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("APP_KEY", TEST_KEY)
        .env("APP_ENV", "production")
        .env("SESSION_DRIVER", "cookie");
    command
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("themes/demo")).unwrap();
    dir
}

fn sqlite_url(dir: &Path) -> String {
    format!("sqlite://{}?mode=rwc", dir.join("db.sqlite").display())
}

fn run(cmd: &mut Command) -> Output {
    cmd.output().unwrap()
}

/// Minimal HTTP/1.1 GET; returns (status, headers, body).
fn get(port: u16, path: &str) -> (u16, String, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let (head, body) = response.split_once("\r\n\r\n").unwrap_or((&response, ""));
    let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (status, head.to_lowercase(), body.to_owned())
}

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn serve(dir: &Path, port: u16) -> Server {
    let child = command(dir)
        .env("SERVER_PORT", port.to_string())
        .env("APP_URL", format!("http://127.0.0.1:{port}"))
        .env("DATABASE_URL", sqlite_url(dir))
        .arg("serve")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let server = Server(child);
    let started = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "server did not start on {port}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    server
}

async fn counts(url: &str) -> (i64, i64, String) {
    let mut db = sqlx::AnyConnection::connect(url).await.unwrap();
    let posts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_posts")
        .fetch_one(&mut db)
        .await
        .unwrap();
    let messages: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM demo_messages")
        .fetch_one(&mut db)
        .await
        .unwrap();
    let first: String =
        sqlx::query_scalar("SELECT slug FROM demo_posts ORDER BY published_at DESC, id DESC")
            .fetch_one(&mut db)
            .await
            .unwrap();
    (posts, messages, first)
}

fn migrate_and_seed(dir: &Path, url: &str) {
    let migrate = run(command(dir)
        .env("DATABASE_URL", url)
        .args(["migrate", "--force"]));
    assert!(
        migrate.status.success(),
        "migrate: {}",
        String::from_utf8_lossy(&migrate.stderr)
    );
    let seed = run(command(dir)
        .env("DATABASE_URL", url)
        .args(["db:seed", "--force"]));
    assert!(
        seed.status.success(),
        "db:seed: {}",
        String::from_utf8_lossy(&seed.stderr)
    );
}

#[test]
fn cli_missing_theme_exits_1() {
    let dir = workspace();
    let output = run(command(dir.path())
        .env("OCTOBER_RS_THEME", "/tmp/october-rs-missing-theme")
        .env("SERVER_PORT", free_port().to_string())
        .arg("serve"));
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(
            "theme folder not found: /tmp/october-rs-missing-theme (set OCTOBER_RS_THEME)"
        )
    );
}

#[test]
fn cli_port_in_use_exits_1() {
    let dir = workspace();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let output = run(command(dir.path())
        .env("SERVER_PORT", port.to_string())
        .arg("serve"));
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(&format!("port {port} is already in use"))
    );
}

#[test]
fn cli_database_cannot_be_opened_exits_1() {
    let dir = workspace();
    let output = run(command(dir.path())
        .env("SERVER_PORT", free_port().to_string())
        .env(
            "DATABASE_URL",
            "sqlite:///nonexistent-dir/october-rs.sqlite?mode=rwc",
        )
        .arg("serve"));
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("cannot open database at"));
}

#[test]
fn cli_serves_placeholder_health_and_404() {
    let dir = workspace();
    let port = free_port();
    let _server = serve(dir.path(), port);
    let (status, headers, body) = get(port, "/");
    assert_eq!(status, 200);
    assert!(
        headers.contains("content-type: text/plain; charset=utf-8"),
        "{headers}"
    );
    assert_eq!(body, "October RS is running");
    assert_eq!(get(port, "/up").0, 200);
    assert_eq!(get(port, "/does-not-exist").0, 404);
}

#[tokio::test]
async fn cli_migrate_and_seed_sqlite() {
    sqlx::any::install_default_drivers();
    let dir = workspace();
    let url = sqlite_url(dir.path());
    migrate_and_seed(dir.path(), &url);
    assert_eq!(counts(&url).await, (25, 0, "demo-post-25".to_owned()));
}

#[tokio::test]
async fn cli_seed_again_keeps_25_posts() {
    sqlx::any::install_default_drivers();
    let dir = workspace();
    let url = sqlite_url(dir.path());
    migrate_and_seed(dir.path(), &url);
    {
        let mut db = sqlx::AnyConnection::connect(&url).await.unwrap();
        sqlx::query(
            "INSERT INTO demo_messages (name, email, message) VALUES ('a', 'a@example.com', 'hi')",
        )
        .execute(&mut db)
        .await
        .unwrap();
    }
    let seed = run(command(dir.path())
        .env("DATABASE_URL", &url)
        .args(["db:seed", "--force"]));
    assert!(seed.status.success());
    let mut db = sqlx::AnyConnection::connect(&url).await.unwrap();
    let (count, min, max): (i64, i64, i64) =
        sqlx::query_as("SELECT COUNT(*), MIN(id), MAX(id) FROM demo_posts")
            .fetch_one(&mut db)
            .await
            .unwrap();
    assert_eq!((count, min, max), (25, 1, 25));
    assert_eq!(counts(&url).await.1, 0);
}

/// MariaDB (CLI-DB-02): runs only when TEST_MARIADB_URL points at an empty database, for example
/// `mysql://october:<password>@127.0.0.1:3306/october_rs_test` from `docker compose up` (ADR 0022).
#[tokio::test]
async fn cli_migrate_and_seed_mariadb() {
    let Ok(url) = std::env::var("TEST_MARIADB_URL") else {
        eprintln!("skipped: TEST_MARIADB_URL is not set (run `mise run services:up`)");
        return;
    };
    sqlx::any::install_default_drivers();
    let dir = workspace();
    migrate_and_seed(dir.path(), &url);
    assert_eq!(counts(&url).await, (25, 0, "demo-post-25".to_owned()));
    let sqlite = sqlite_url(dir.path());
    migrate_and_seed(dir.path(), &sqlite);
    let rows = |url: String| async move {
        let mut db = sqlx::AnyConnection::connect(&url).await.unwrap();
        let rows: Vec<(i64, String, String)> =
            sqlx::query_as("SELECT id, slug, title FROM demo_posts ORDER BY id")
                .fetch_all(&mut db)
                .await
                .unwrap();
        rows
    };
    assert_eq!(rows(url).await, rows(sqlite).await);
}
