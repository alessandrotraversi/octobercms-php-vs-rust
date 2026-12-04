//! F09 contract: `october-rs compat:check` exit codes and formats.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::path::{Path, PathBuf};

use support::*;

fn case(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures/compat")
        .join(name)
        .join("theme")
}

#[test]
fn exit_codes_formats_and_strict() {
    let dir = workspace();
    let check = |args: &[&str]| run(command(dir.path()).arg("compat:check").args(args));

    let clean = check(&[case("clean").to_str().unwrap()]);
    assert_eq!(
        clean.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&clean.stderr)
    );
    let text = String::from_utf8_lossy(&clean.stdout);
    assert!(
        text.trim_end()
            .ends_with("0 unsupported, 5 rewritten, 2 supported in 4 files"),
        "{text}"
    );

    let strict = check(&[case("clean").to_str().unwrap(), "--strict"]);
    assert_eq!(strict.status.code(), Some(2));

    let php = check(&[case("php-code").to_str().unwrap(), "--format", "json"]);
    assert_eq!(php.status.code(), Some(2));
    let json: serde_json::Value = serde_json::from_slice(&php.stdout).unwrap();
    assert_eq!(json["summary"]["unsupported"], 1);
    assert_eq!(json["findings"][0]["construct"], "php-code");
    assert_eq!(json["findings"][0]["line"], 4);

    let missing = check(&["/nonexistent/theme"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&missing.stderr)
            .contains("theme folder not found: /nonexistent/theme")
    );

    let bad_format = check(&[case("clean").to_str().unwrap(), "--format", "xml"]);
    assert_eq!(bad_format.status.code(), Some(1));
}
