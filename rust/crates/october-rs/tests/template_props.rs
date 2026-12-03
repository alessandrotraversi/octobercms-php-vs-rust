//! F03: the translator never panics and never changes the number of lines.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use october_rs::template::translate;
use proptest::prelude::*;

/// Markup built from the pieces that steer the translator.
fn markup() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just("{% partial \"card\" a=1\n b={x: 2} %}".to_owned()),
        Just("{% partial 'c' body %}".to_owned()),
        Just("{% endpartial %}".to_owned()),
        Just("{% put scripts %}".to_owned()),
        Just("{% endput %}".to_owned()),
        Just("{% placeholder side default %}".to_owned()),
        Just("{% endplaceholder %}".to_owned()),
        Just("{% flash success %}".to_owned()),
        Just("{% endflash %}".to_owned()),
        Just("{%- page\n-%}".to_owned()),
        Just("{% content 'a.htm' n=\"x\" %}".to_owned()),
        Just("{% component 'posts' %}".to_owned()),
        Just("{% for k, v in\n m %}".to_owned()),
        Just("{% elseif x %}".to_owned()),
        Just("{% verbatim %}".to_owned()),
        Just("{% endverbatim %}".to_owned()),
        Just("{{ {a: null} }}".to_owned()),
        Just("{#".to_owned()),
        Just("#}".to_owned()),
        Just("{{".to_owned()),
        Just("}}".to_owned()),
        Just("{%".to_owned()),
        Just("%}".to_owned()),
        Just("\"".to_owned()),
        Just("\n".to_owned()),
        Just("\r\n".to_owned()),
        "[^{}%#]{0,8}",
        "\\PC{0,4}",
    ];
    prop::collection::vec(piece, 0..40).prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    #[test]
    fn line_count_is_preserved(text in markup()) {
        let translated = translate(&text, 1);
        prop_assert_eq!(translated.source.matches('\n').count(), text.matches('\n').count());
    }

    #[test]
    fn diagnostics_stay_inside_the_file(text in markup(), first in 1usize..500) {
        let translated = translate(&text, first);
        let last = first + text.matches('\n').count();
        for d in &translated.diagnostics {
            prop_assert!(d.line >= first && d.line <= last, "{:?}", d);
            prop_assert!(d.column >= 1);
        }
    }

    #[test]
    fn source_map_never_panics(text in markup(), line in 1usize..60, column in 1usize..200) {
        let translated = translate(&text, 1);
        let (mapped, _) = translated.original_position(line, column);
        prop_assert!(mapped >= 1);
    }

    #[test]
    fn arbitrary_text_never_panics(text in "\\PC{0,300}") {
        let translated = translate(&text, 1);
        prop_assert_eq!(translated.source.matches('\n').count(), text.matches('\n').count());
    }
}

/// PRD F03: 1 MB of markup in under 50 ms. Timed only in release builds (`cargo test --release`).
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "timing is meaningful only in release builds"
)]
fn one_megabyte_in_under_50_ms() {
    let block = "<article class=\"post\">\n  <h2>{{ post.title }}</h2>\n  {% partial \"card\" post=post n={a: 1} %}\n  {% put scripts %}<script src=\"x.js\"></script>{% endput %}\n  {% for k, v in post.meta %}<dd>{{ k }}: {{ v|raw }}</dd>{% endfor %}\n  {% if post.tags is not empty %}{{ post.tags|join(', ') }}{% endif %}\n</article>\n";
    let markup = block.repeat(1_048_576 / block.len() + 1);
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        let translated = translate(&markup, 1);
        best = best.min(start.elapsed());
        assert!(translated.unsupported().next().is_none());
    }
    println!("translated {} bytes in {best:?}", markup.len());
    assert!(best < Duration::from_millis(50), "{best:?}");
}
