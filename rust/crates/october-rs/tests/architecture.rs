//! Architecture guard rails from ADR 0003 and the F01 contract (CLI-ARCH-01, CLI-ARCH-02).

// Test helpers may panic: a failed setup is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

/// The framework's crate path, written so this file does not match its own search.
const NEEDLE: &str = concat!("lara", "vel::");

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn laravel_only_in_framework() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    rust_files(crates, &mut files);
    let users: Vec<_> = files
        .iter()
        .filter(|path| !path.components().any(|c| c.as_os_str() == "target"))
        .filter(|path| std::fs::read_to_string(path).unwrap().contains(NEEDLE))
        .collect();
    assert!(
        !users.is_empty(),
        "expected the framework module to use Laravel Rust"
    );
    let framework = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("framework");
    for path in users {
        assert!(
            path.starts_with(&framework),
            "{} uses Laravel Rust outside src/framework/",
            path.display()
        );
    }
}

#[test]
fn laravel_rust_pinned_exactly() {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    let line = manifest
        .lines()
        .find(|line| line.trim_start().starts_with("laravel-rust"))
        .expect("laravel-rust dependency");
    assert!(line.contains("version = \"="), "not an exact pin: {line}");
    assert!(
        line.contains("default-features = false"),
        "default features enabled: {line}"
    );
    assert!(
        line.contains("\"database-sqlite\"") && line.contains("\"database-mysql\""),
        "drivers: {line}"
    );
}
