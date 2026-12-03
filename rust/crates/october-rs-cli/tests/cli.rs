//! Spawns the `october-rs` binary (F01 contract: CLI and HTTP items that do not need the scripts).

// Test helpers may panic: a failed setup is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::net::TcpListener;
use std::path::Path;

use sqlx::Connection;
use support::*;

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
