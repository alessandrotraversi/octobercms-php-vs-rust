//! Twig expressions: a small tokenizer, `key=value` argument lists for October tags, and the rewrites
//! that turn a Twig expression into a MiniJinja one (ADR 0006).

use std::ops::Range;

use super::Status;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Space,
    Name,
    Number,
    String,
    Punct,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tok {
    pub kind: Kind,
    pub range: Range<usize>,
}

const TWO_CHAR: [&str; 10] = ["==", "!=", "<=", ">=", "??", "?:", "..", "**", "//", "=>"];

/// End (exclusive) of the string literal that starts at `start`; the input length if unterminated.
pub fn string_end(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

pub fn tokens(source: &str) -> Vec<Tok> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let c = bytes[i];
        let kind = if c.is_ascii_whitespace() {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            Kind::Space
        } else if c == b'"' || c == b'\'' {
            i = string_end(bytes, i);
            Kind::String
        } else if c.is_ascii_digit() {
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || (bytes[i] == b'.' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit)))
            {
                i += 1;
            }
            Kind::Number
        } else if is_name_byte(c) {
            while i < bytes.len() && is_name_byte(bytes[i]) {
                i += 1;
            }
            Kind::Name
        } else {
            i += if TWO_CHAR.iter().any(|op| source[i..].starts_with(op)) {
                2
            } else {
                1
            };
            Kind::Punct
        };
        out.push(Tok {
            kind,
            range: start..i,
        });
    }
    out
}

#[derive(Debug, Clone, Copy)]
enum Operator {
    Conditional,
    Coalesce,
    Range,
}

/// Something the expression rewrite did or could not do, at a byte offset of its input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub offset: usize,
    pub construct: &'static str,
    pub status: Status,
    pub reason: String,
}

/// Rewrites a Twig expression for MiniJinja:
/// - unquoted hash keys `{title: x}` become `{"title": x}`;
/// - `null` becomes `none` (so `is null` works as `is none`).
///
/// - `? :`, `?:`, `??` and `..` become MiniJinja expressions (see `operators`).
///
/// Reports Twig-only syntax that is left as it is: `starts with`, `ends with`,
/// `matches`, `#{}` interpolation, and names starting with `__` (reserved for October RS, except
/// `__SELF__`, the component inside its own markup).
pub fn rewrite(source: &str) -> (String, Vec<Note>) {
    let toks = tokens(source);
    let significant: Vec<usize> = (0..toks.len())
        .filter(|&i| toks[i].kind != Kind::Space)
        .collect();
    let text_of = |i: usize| &source[toks[i].range.clone()];
    let mut out = String::with_capacity(source.len() + 8);
    let mut notes = Vec::new();
    let mut brackets: Vec<u8> = Vec::new();
    let mut first_key = None;
    let mut first_operator = None;
    let mut copied = 0;
    for (position, &index) in significant.iter().enumerate() {
        let tok = &toks[index];
        let text = text_of(index);
        let prev = position.checked_sub(1).map(|p| text_of(significant[p]));
        let next = significant.get(position + 1).map(|&n| text_of(n));
        let unsupported = |construct: &'static str, reason: String| Note {
            offset: tok.range.start,
            construct,
            status: Status::Unsupported,
            reason,
        };
        let note = match tok.kind {
            Kind::Name if prev != Some(".") && text.starts_with("__") && text != "__SELF__" => {
                Some(unsupported(
                    "reserved-name",
                    "names starting with `__` are reserved for October RS".to_owned(),
                ))
            }
            Kind::Name if matches!(text, "starts" | "ends") && next == Some("with") => {
                Some(unsupported(
                    "operator",
                    format!("the `{text} with` operator is not translated"),
                ))
            }
            Kind::Name
                if prev == Some("|")
                    && !text.starts_with("__")
                    && !super::filters::is_known(text) =>
            {
                Some(unsupported(
                    "filter",
                    format!("the `|{text}` filter is not available on October RS"),
                ))
            }
            Kind::Name if text == "matches" && prev.is_some() => Some(unsupported(
                "operator",
                "the `matches` operator is not translated".to_owned(),
            )),
            Kind::String if text.starts_with('"') && text.contains("#{") => Some(unsupported(
                "interpolation",
                "string interpolation `#{…}` is not translated".to_owned(),
            )),
            Kind::Punct => match text {
                "?" | "?:" | "??" => {
                    first_operator.get_or_insert((
                        tok.range.start,
                        if text == "??" {
                            Operator::Coalesce
                        } else {
                            Operator::Conditional
                        },
                    ));
                    None
                }
                ".." => {
                    first_operator.get_or_insert((tok.range.start, Operator::Range));
                    None
                }
                "=>" => Some(unsupported(
                    "arrow-function",
                    "arrow functions (`x => …`) are not translated".to_owned(),
                )),
                _ => None,
            },
            _ => None,
        };
        notes.extend(note);
        // Copy everything up to this token unchanged (whitespace included).
        out.push_str(&source[copied..tok.range.start]);
        copied = tok.range.end;
        let is_key = tok.kind == Kind::Name
            && brackets.last() == Some(&b'{')
            && matches!(prev, Some("{" | ","))
            && next == Some(":");
        if is_key {
            first_key.get_or_insert(tok.range.start);
            out.push('"');
            out.push_str(text);
            out.push('"');
        } else if tok.kind == Kind::Name && matches!(text, "null" | "NULL") && prev != Some(".") {
            out.push_str("none");
        } else {
            out.push_str(text);
        }
        match text {
            "(" | "[" | "{" => brackets.push(text.as_bytes()[0]),
            ")" | "]" | "}" => {
                brackets.pop();
            }
            _ => {}
        }
    }
    out.push_str(&source[copied..]);
    if let Some((offset, operator)) = first_operator {
        let name = match operator {
            Operator::Coalesce => "the null-coalescing operator `??`",
            Operator::Conditional => "the conditional operator `? :`",
            Operator::Range => "the range operator `..`",
        };
        match super::operators::rewrite(&out) {
            Ok(rewritten) => {
                out = rewritten;
                notes.push(Note {
                    offset,
                    construct: "operator",
                    status: Status::SupportedWithRewrite,
                    reason: format!("{name} is rewritten for MiniJinja"),
                });
            }
            Err(error) => notes.push(Note {
                offset,
                construct: "operator",
                status: Status::Unsupported,
                reason: format!("{name} could not be translated: {error}"),
            }),
        }
    }
    if let Some(offset) = first_key {
        notes.push(Note {
            offset,
            construct: "hash",
            status: Status::SupportedWithRewrite,
            reason: "unquoted hash keys are quoted for MiniJinja".to_owned(),
        });
    }
    (out, notes)
}

/// The arguments of an October tag: a head (`"card"`, `sidebar default`) and `key=value` pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args<'a> {
    pub head: &'a str,
    /// Offset of `head` in the input.
    pub head_offset: usize,
    /// `(key, value, offset of value)`.
    pub pairs: Vec<(&'a str, &'a str, usize)>,
}

/// Splits `"card" post=post title="A b"` (commas between pairs are optional).
pub fn split_args(source: &str) -> Args<'_> {
    let toks = tokens(source);
    let mut depth = 0usize;
    let mut starts = Vec::new();
    for (i, tok) in toks.iter().enumerate() {
        let text = &source[tok.range.clone()];
        match text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 && tok.kind == Kind::Name {
            let next = toks[i + 1..].iter().find(|t| t.kind != Kind::Space);
            if next.is_some_and(|t| &source[t.range.clone()] == "=") {
                starts.push(i);
            }
        }
    }
    let head_end = starts
        .first()
        .map_or(source.len(), |&i| toks[i].range.start);
    let (head, head_offset) = trim_with_offset(source, 0..head_end);
    let mut pairs = Vec::new();
    for (n, &i) in starts.iter().enumerate() {
        let key = &source[toks[i].range.clone()];
        let equals = toks[i + 1..]
            .iter()
            .find(|t| t.kind != Kind::Space)
            .map_or(toks[i].range.end, |t| t.range.end);
        let end = starts
            .get(n + 1)
            .map_or(source.len(), |&next| toks[next].range.start);
        let (value, offset) = trim_with_offset(source, equals..end);
        pairs.push((key, value, offset));
    }
    Args {
        head,
        head_offset,
        pairs,
    }
}

/// Trims whitespace and trailing commas.
fn trim_with_offset(source: &str, range: Range<usize>) -> (&str, usize) {
    let text = &source[range.clone()];
    let leading = text.len() - text.trim_start().len();
    let trimmed = text.trim().trim_end_matches(',').trim_end();
    (trimmed, range.start + leading)
}

/// If `head` ends with the bare word `flag` after an operand (`"card" body`), returns the head
/// without it.
pub fn strip_trailing_flag<'a>(head: &'a str, flag: &str) -> Option<&'a str> {
    let toks: Vec<Tok> = tokens(head)
        .into_iter()
        .filter(|t| t.kind != Kind::Space)
        .collect();
    let [.., before, last] = toks.as_slice() else {
        return None;
    };
    let operand = matches!(before.kind, Kind::String | Kind::Name | Kind::Number)
        || matches!(&head[before.range.clone()], ")" | "]");
    (last.kind == Kind::Name
        && &head[last.range.clone()] == flag
        && operand
        && before.range.end < last.range.start)
        .then(|| head[..before.range.end].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_keys_are_quoted_and_null_becomes_none() {
        let (out, notes) = rewrite(" {title: post.title, 'x': 1, n: {a: null}} ");
        assert_eq!(out, r#" {"title": post.title, 'x': 1, "n": {"a": none}} "#);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].construct, "hash");
        let (out, notes) = rewrite("x is null and y.null");
        assert_eq!(out, "x is none and y.null");
        assert!(notes.is_empty());
    }

    #[test]
    fn plain_expressions_are_unchanged() {
        for source in [
            "a ~ b|upper",
            "items|length > 0",
            "  x  ",
            "f(a, b=1)",
            "'a:b'",
            "x[1:2]",
        ] {
            let (out, notes) = rewrite(source);
            assert_eq!(out, source);
            assert!(notes.is_empty(), "{source}: {notes:?}");
        }
    }

    #[test]
    fn twig_only_syntax_is_reported() {
        let constructs = |source: &str| -> Vec<String> {
            rewrite(source).1.into_iter().map(|n| n.reason).collect()
        };
        assert_eq!(
            constructs("a ?? b")[0],
            "the null-coalescing operator `??` is rewritten for MiniJinja"
        );
        assert_eq!(
            constructs("a ? b : c")[0],
            "the conditional operator `? :` is rewritten for MiniJinja"
        );
        assert_eq!(rewrite("a ? b : c").0, "(b if a else c)");
        assert_eq!(
            constructs("a ? : b")[0],
            "the conditional operator `? :` could not be translated: operator without an operand"
        );
        assert_eq!(
            constructs("1..5")[0],
            "the range operator `..` is rewritten for MiniJinja"
        );
        assert_eq!(
            constructs("a starts with 'b'")[0],
            "the `starts with` operator is not translated"
        );
        assert_eq!(
            constructs("\"Hi #{name}\"")[0],
            "string interpolation `#{…}` is not translated"
        );
        assert_eq!(
            constructs("__page()")[0],
            "names starting with `__` are reserved for October RS"
        );
        assert!(constructs("'Hi #{name}'").is_empty());
        assert_eq!(
            constructs("x|nope")[0],
            "the `|nope` filter is not available on October RS"
        );
        assert!(constructs("x|upper|date('Y')|raw").is_empty());
        assert_eq!(
            constructs("xs|map(x => x * 2)"),
            vec![
                "the `|map` filter is not available on October RS",
                "arrow functions (`x => …`) are not translated",
            ]
        );
        assert!(constructs("__SELF__.posts").is_empty());
    }

    #[test]
    fn splits_partial_arguments() {
        let args = split_args(r#" "card" post=post title = "A b", n={a: 1}  "#);
        assert_eq!(args.head, r#""card""#);
        assert_eq!(
            args.pairs
                .iter()
                .map(|(k, v, _)| (*k, *v))
                .collect::<Vec<_>>(),
            vec![("post", "post"), ("title", r#""A b""#), ("n", "{a: 1}")]
        );
        let source = r#" "card" post=post "#;
        let args = split_args(source);
        assert_eq!(&source[args.pairs[0].2..args.pairs[0].2 + 4], "post");
        assert_eq!(split_args(" f(a=1) ").pairs.len(), 0);
        assert_eq!(split_args(" a == b ").pairs.len(), 0);
    }

    #[test]
    fn trailing_flag() {
        assert_eq!(
            strip_trailing_flag(r#""card" body"#, "body"),
            Some(r#""card""#)
        );
        assert_eq!(strip_trailing_flag("name body", "body"), Some("name"));
        assert_eq!(strip_trailing_flag("body", "body"), None);
        assert_eq!(strip_trailing_flag("a ~ body", "body"), None);
        assert_eq!(strip_trailing_flag(r#""card""#, "body"), None);
    }
}
