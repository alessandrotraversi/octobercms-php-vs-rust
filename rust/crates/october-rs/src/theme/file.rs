//! Splitting an October template into its sections (ADR 0004).
//!
//! Lines equal to `==` (trailing whitespace and `\r` ignored) separate sections. Only the first
//! two separators count; later `==` lines belong to the markup. One section is markup; two are
//! settings + markup; three are settings + PHP code + markup.

use serde::Serialize;

use super::ini::{self, Ini, IniError};

/// The PHP code section: recorded, never executed (ADR 0011).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodeSection {
    /// First and last line of the section's text (1-based, inclusive).
    pub start_line: usize,
    pub end_line: usize,
    /// Names of the functions declared in it, in order (`onStart`, `onEnd`, handlers, …).
    pub functions: Vec<String>,
    #[serde(skip)]
    pub text: String,
}

/// A parsed template file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sections {
    pub settings: Ini,
    pub code: Option<CodeSection>,
    pub markup: String,
    /// File line on which the markup starts (1-based).
    pub markup_first_line: usize,
}

/// Splits and parses `text`.
pub fn parse(text: &str) -> Result<Sections, IniError> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let separators: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim_end() == "==")
        .map(|(index, _)| index)
        .take(2)
        .collect();
    let join = |from: usize, to: usize| lines[from..to].concat();
    match separators.as_slice() {
        [] => Ok(Sections {
            settings: Ini::default(),
            code: None,
            markup: text.to_owned(),
            markup_first_line: 1,
        }),
        [first] => Ok(Sections {
            settings: ini::parse(&join(0, *first), 1)?,
            code: None,
            markup: join(first + 1, lines.len()),
            markup_first_line: first + 2,
        }),
        [first, second, ..] => {
            let code_text = join(first + 1, *second);
            Ok(Sections {
                settings: ini::parse(&join(0, *first), 1)?,
                code: Some(CodeSection {
                    start_line: first + 2,
                    end_line: *second,
                    functions: function_names(&code_text),
                    text: code_text,
                }),
                markup: join(second + 1, lines.len()),
                markup_first_line: second + 2,
            })
        }
    }
}

/// `function name(` declarations, for reporting only.
fn function_names(code: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = code;
    while let Some(position) = rest.find("function") {
        let before_ok =
            position == 0 || !rest[..position].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        rest = &rest[position + "function".len()..];
        if !before_ok || !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let name: String = rest
            .trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty()
            && rest.trim_start()[name.len()..]
                .trim_start()
                .starts_with('(')
        {
            names.push(name);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_section_is_markup() {
        let sections = parse("<p>This is a partial</p>\n").unwrap();
        assert!(sections.settings.root.is_empty());
        assert!(sections.code.is_none());
        assert_eq!(sections.markup, "<p>This is a partial</p>\n");
        assert_eq!(sections.markup_first_line, 1);
    }

    #[test]
    fn two_sections_are_settings_and_markup() {
        let sections = parse("url = \"/blog\"\nlayout = \"default\"\n==\n<h1>Blog</h1>\n").unwrap();
        assert_eq!(
            sections.settings.get("url").unwrap().value.as_str(),
            Some("/blog")
        );
        assert!(sections.code.is_none());
        assert_eq!(sections.markup, "<h1>Blog</h1>\n");
        assert_eq!(sections.markup_first_line, 4);
    }

    #[test]
    fn three_sections_are_settings_code_and_markup() {
        let text = "url = \"/blog\"\n==\n<?php\nfunction onStart()\n{\n    $this['posts'] = [];\n}\nfunction onSubmit() {}\n?>\n==\n<h1>{{ posts|length }}</h1>\n";
        let sections = parse(text).unwrap();
        let code = sections.code.unwrap();
        assert_eq!((code.start_line, code.end_line), (3, 9));
        assert_eq!(code.functions, vec!["onStart", "onSubmit"]);
        assert_eq!(sections.markup, "<h1>{{ posts|length }}</h1>\n");
        assert_eq!(sections.markup_first_line, 11);
    }

    #[test]
    fn later_separators_belong_to_markup() {
        let sections = parse("a = 1\n==\ncode\n==\nmarkup\n==\nmore\n").unwrap();
        assert_eq!(sections.markup, "markup\n==\nmore\n");
    }

    #[test]
    fn crlf_and_trailing_spaces_on_separator() {
        let sections = parse("title = \"T\"\r\n==  \r\n<p>x</p>\r\n").unwrap();
        assert_eq!(
            sections.settings.get("title").unwrap().value.as_str(),
            Some("T")
        );
        assert_eq!(sections.markup, "<p>x</p>\r\n");
    }

    #[test]
    fn indented_equals_is_not_a_separator() {
        let sections = parse("<pre>\n  ==\n</pre>\n").unwrap();
        assert!(sections.settings.root.is_empty());
        assert_eq!(sections.markup_first_line, 1);
    }

    #[test]
    fn settings_errors_use_file_lines() {
        let error = parse("url = \"/\"\ntitle blog\n==\n<p></p>\n").unwrap_err();
        assert_eq!(error.line, 2);
    }

    #[test]
    fn function_names_ignore_words_containing_function() {
        assert_eq!(
            function_names("$dysfunction = 1; function onEnd() {}"),
            vec!["onEnd"]
        );
    }
}
