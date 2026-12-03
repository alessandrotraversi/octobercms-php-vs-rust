//! F02: the section splitter and INI parser never panic, whatever the input.

use october_rs::theme::{file, ini};
use proptest::prelude::*;

/// Lines built from the pieces that steer the parsers: separators, headers, quotes, brackets.
fn theme_like() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just("==".to_owned()),
        Just("== ".to_owned()),
        Just("[".to_owned()),
        Just("]".to_owned()),
        Just("[a b]".to_owned()),
        Just("\"".to_owned()),
        Just("'".to_owned()),
        Just("=".to_owned()),
        Just("key[] = v".to_owned()),
        Just("<?php".to_owned()),
        Just("?>".to_owned()),
        Just("\r".to_owned()),
        Just(";".to_owned()),
        ".{0,12}",
    ];
    prop::collection::vec((piece, prop::bool::ANY), 0..40).prop_map(|parts| {
        parts
            .into_iter()
            .map(|(text, newline)| if newline { format!("{text}\n") } else { text })
            .collect()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn file_parse_never_panics(text in theme_like()) {
        let _ = file::parse(&text);
    }

    #[test]
    fn ini_parse_never_panics(text in theme_like(), first_line in 1usize..1000) {
        let _ = ini::parse(&text, first_line);
    }

    #[test]
    fn arbitrary_unicode_never_panics(text in "\\PC{0,400}") {
        let _ = file::parse(&text);
        let _ = ini::parse(&text, 1);
    }

    #[test]
    fn errors_point_inside_the_input(text in theme_like()) {
        if let Err(error) = file::parse(&text) {
            prop_assert!(error.line >= 1 && error.line <= text.lines().count().max(1));
        }
    }
}
