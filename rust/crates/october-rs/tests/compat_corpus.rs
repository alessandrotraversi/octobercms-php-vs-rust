//! F09: every case in `tests/fixtures/compat/` reports exactly its expected findings.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::time::{Duration, Instant};

use october_rs::compat;
use october_rs::component::Registry;

fn corpus() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/compat")
}

#[test]
fn corpus_cases_match_their_expected_reports() {
    let registry = Registry::builtin();
    let mut cases = 0;
    for entry in std::fs::read_dir(corpus()).unwrap() {
        let dir = entry.unwrap().path();
        if !dir.join("theme").is_dir() {
            continue;
        }
        cases += 1;
        let report = compat::check(&dir.join("theme"), &registry).unwrap();
        let actual = serde_json::to_value(&report.findings).unwrap();
        let expected: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("expected-report.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(actual, expected, "{}", dir.display());
    }
    assert_eq!(cases, 6);
}

#[test]
fn exit_codes_and_summary() {
    let registry = Registry::builtin();
    let clean = compat::check(&corpus().join("clean/theme"), &registry).unwrap();
    assert_eq!(clean.exit_code(false), 0);
    assert_eq!(clean.exit_code(true), 2, "--strict fails on rewrites");
    assert_eq!(
        clean.summary_line(),
        "0 unsupported, 5 rewritten, 2 supported in 4 files"
    );
    let php = compat::check(&corpus().join("php-code/theme"), &registry).unwrap();
    assert_eq!(php.exit_code(false), 2);
    assert!(php.to_text().contains("Unsupported: will not run on October RS (1)\n  pages/home.htm\n    line 4    php-code: PHP code section (onStart(), onEnd())."));
    assert!(
        compat::check(Path::new("/nonexistent/theme"), &registry)
            .unwrap_err()
            .starts_with("theme folder not found")
    );
}

/// PRD F09: 200 files in under 2 seconds. Timed in every build (debug is slower and still fits).
#[test]
fn two_hundred_files_in_under_two_seconds() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..100 {
        let page = dir.path().join(format!("pages/p{i}.htm"));
        std::fs::create_dir_all(page.parent().unwrap()).unwrap();
        std::fs::write(
            page,
            format!(
                "url = \"/p{i}/:slug?\"\ntitle = \"Page {i}\"\n\n[blogPosts]\npostsPerPage = 5\n==\n{}",
                "<section>{% partial \"card\" title=this.page.title %}{% if x is empty %}{{ y|upper }}{% endif %}</section>\n".repeat(40)
            ),
        )
        .unwrap();
        let partial = dir.path().join(format!("partials/c{i}.htm"));
        std::fs::create_dir_all(partial.parent().unwrap()).unwrap();
        std::fs::write(partial, "<div>{{ title }}</div>\n".repeat(50)).unwrap();
    }
    let start = Instant::now();
    let report = compat::check(dir.path(), &Registry::builtin()).unwrap();
    let elapsed = start.elapsed();
    assert_eq!(report.files, 200);
    println!("200 files checked in {elapsed:?}");
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
}

#[test]
fn core_components_are_named_as_core() {
    let dir = tempfile::tempdir().unwrap();
    let page = dir.path().join("pages/blog.htm");
    std::fs::create_dir_all(page.parent().unwrap()).unwrap();
    std::fs::write(
        &page,
        "url = \"/blog\"\n\n[collection posts]\nhandle = \"Blog\\Post\"\n\n[demoTodo]\n==\nx\n",
    )
    .unwrap();
    let report = compat::check(dir.path(), &Registry::builtin()).unwrap();
    let reasons: Vec<&str> = report
        .findings
        .iter()
        .filter(|f| f.construct == "component")
        .map(|f| f.reason.as_str())
        .collect();
    assert!(
        reasons[0].starts_with("`collection` is a component of October's Tailor module"),
        "{reasons:?}"
    );
    assert!(
        reasons[1].contains("Components from October plugins do not run on October RS yet"),
        "{reasons:?}"
    );
}
