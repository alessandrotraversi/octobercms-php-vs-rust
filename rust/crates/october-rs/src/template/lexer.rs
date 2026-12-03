//! Splits October Twig markup into text, `{{ }}`, `{% %}`, `{# #}` and raw regions (ADR 0006).
//!
//! Strings inside tags are skipped as units and brackets are counted, so `%}` or `}}` inside a string
//! or a hash literal does not end the tag. The body of `{% verbatim %}` / `{% raw %}` is one token that
//! is never looked into.

use std::ops::Range;

use super::expr::string_end;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Text,
    Var,
    Tag,
    Comment,
    /// The body of a `{% verbatim %}` or `{% raw %}` region.
    Raw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    /// The whole token, delimiters included.
    pub span: Range<usize>,
    /// Between the delimiters, without whitespace-control markers.
    pub inner: Range<usize>,
    pub trim_left: bool,
    pub trim_right: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub offset: usize,
    pub message: String,
}

impl Token {
    fn plain(kind: TokenKind, span: Range<usize>) -> Self {
        Self {
            kind,
            inner: span.clone(),
            span,
            trim_left: false,
            trim_right: false,
        }
    }
}

/// The first word of a tag (`partial`, `endput`, …), or `""`.
pub fn tag_name<'a>(source: &'a str, token: &Token) -> &'a str {
    let inner = source[token.inner.clone()].trim_start();
    let end = inner
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(inner.len());
    &inner[..end]
}

pub fn lex(source: &str) -> (Vec<Token>, Vec<LexError>) {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut errors = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let Some(start) = next_open(bytes, pos) else {
            tokens.push(Token::plain(TokenKind::Text, pos..bytes.len()));
            break;
        };
        if start > pos {
            tokens.push(Token::plain(TokenKind::Text, pos..start));
        }
        if bytes[start + 1] == b'#' {
            match source[start + 2..].find("#}") {
                Some(end) => {
                    let end = start + 2 + end + 2;
                    tokens.push(Token::plain(TokenKind::Comment, start..end));
                    pos = end;
                }
                None => {
                    errors.push(LexError {
                        offset: start,
                        message: "comment `{#` is never closed".to_owned(),
                    });
                    tokens.push(Token::plain(TokenKind::Text, start..bytes.len()));
                    break;
                }
            }
            continue;
        }
        let (kind, closer) = if bytes[start + 1] == b'{' {
            (TokenKind::Var, b'}')
        } else {
            (TokenKind::Tag, b'%')
        };
        let Some(token) = scan_block(bytes, start, kind, closer) else {
            let what = if kind == TokenKind::Var { "{{" } else { "{%" };
            errors.push(LexError {
                offset: start,
                message: format!("`{what}` is never closed"),
            });
            tokens.push(Token::plain(TokenKind::Text, start..bytes.len()));
            break;
        };
        pos = token.span.end;
        let raw_end = match (kind, tag_name(source, &token)) {
            (TokenKind::Tag, "verbatim") => Some("endverbatim"),
            (TokenKind::Tag, "raw") => Some("endraw"),
            _ => None,
        };
        tokens.push(token);
        if let Some(end_name) = raw_end {
            match find_end_tag(source, pos, end_name) {
                Some(end) => {
                    if end > pos {
                        tokens.push(Token::plain(TokenKind::Raw, pos..end));
                    }
                    pos = end;
                }
                None => {
                    errors.push(LexError {
                        offset: pos,
                        message: format!("`{end_name}` is missing"),
                    });
                    tokens.push(Token::plain(TokenKind::Raw, pos..bytes.len()));
                    break;
                }
            }
        }
    }
    (tokens, errors)
}

fn next_open(bytes: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 1 < bytes.len() {
        if bytes[i] == b'{' && matches!(bytes[i + 1], b'{' | b'%' | b'#') {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Scans `{{ … }}` or `{% … %}` starting at `start`. Returns `None` if it is never closed.
fn scan_block(bytes: &[u8], start: usize, kind: TokenKind, closer: u8) -> Option<Token> {
    let mut i = start + 2;
    let trim_left = matches!(bytes.get(i), Some(b'-' | b'~'));
    if trim_left {
        i += 1;
    }
    let inner_start = i;
    let mut depth = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if depth == 0 {
            let closes =
                |at: usize| bytes.get(at) == Some(&closer) && bytes.get(at + 1) == Some(&b'}');
            if matches!(c, b'-' | b'~') && closes(i + 1) {
                return Some(Token {
                    kind,
                    span: start..i + 3,
                    inner: inner_start..i,
                    trim_left,
                    trim_right: true,
                });
            }
            if closes(i) {
                return Some(Token {
                    kind,
                    span: start..i + 2,
                    inner: inner_start..i,
                    trim_left,
                    trim_right: false,
                });
            }
        }
        match c {
            b'"' | b'\'' => {
                i = string_end(bytes, i);
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Finds the start of `{% end_name %}` (with optional whitespace-control markers) at or after `from`.
fn find_end_tag(source: &str, from: usize, end_name: &str) -> Option<usize> {
    let mut search = from;
    while let Some(found) = source[search..].find("{%") {
        let at = search + found;
        let rest = source[at + 2..].trim_start_matches(['-', '~']).trim_start();
        if let Some(after) = rest.strip_prefix(end_name) {
            let after = after.trim_start().trim_start_matches(['-', '~']);
            if after.starts_with("%}") {
                return Some(at);
            }
        }
        search = at + 2;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<(TokenKind, &str)> {
        lex(source)
            .0
            .into_iter()
            .map(|t| (t.kind, &source[t.span]))
            .collect()
    }

    #[test]
    fn splits_text_vars_tags_and_comments() {
        assert_eq!(
            kinds("a{{ x }}b{% if y %}c{# z #}"),
            vec![
                (TokenKind::Text, "a"),
                (TokenKind::Var, "{{ x }}"),
                (TokenKind::Text, "b"),
                (TokenKind::Tag, "{% if y %}"),
                (TokenKind::Text, "c"),
                (TokenKind::Comment, "{# z #}"),
            ]
        );
    }

    #[test]
    fn closers_inside_strings_and_hashes_do_not_end_the_tag() {
        let source = r#"{% partial "a %}" x={a: {b: 1}} %}{{ "}}" }}"#;
        let (tokens, errors) = lex(source);
        assert!(errors.is_empty());
        assert_eq!(tokens.len(), 2);
        assert_eq!(
            &source[tokens[0].inner.clone()],
            r#" partial "a %}" x={a: {b: 1}} "#
        );
    }

    #[test]
    fn whitespace_control_markers() {
        let source = "{%- page -%}{{- x -}}";
        let (tokens, _) = lex(source);
        assert!(tokens[0].trim_left && tokens[0].trim_right);
        assert_eq!(&source[tokens[0].inner.clone()], " page ");
        assert!(tokens[1].trim_left && tokens[1].trim_right);
    }

    #[test]
    fn verbatim_body_is_one_raw_token() {
        let source = "{% verbatim %}{% partial 'x' %}{{ y }}{%- endverbatim %}!";
        assert_eq!(
            kinds(source),
            vec![
                (TokenKind::Tag, "{% verbatim %}"),
                (TokenKind::Raw, "{% partial 'x' %}{{ y }}"),
                (TokenKind::Tag, "{%- endverbatim %}"),
                (TokenKind::Text, "!"),
            ]
        );
    }

    #[test]
    fn unclosed_constructs_become_text_with_an_error() {
        let (tokens, errors) = lex("ok {% if x ");
        assert_eq!(tokens.last().map(|t| t.kind), Some(TokenKind::Text));
        assert_eq!(errors[0].offset, 3);
        assert_eq!(errors[0].message, "`{%` is never closed");
        assert_eq!(lex("{# x").1[0].message, "comment `{#` is never closed");
        assert_eq!(lex("{% raw %}x").1[0].message, "`endraw` is missing");
    }

    #[test]
    fn lone_braces_are_text() {
        assert_eq!(kinds("a { b } {"), vec![(TokenKind::Text, "a { b } {")]);
    }
}
