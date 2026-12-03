//! The settings section of an October template: a small INI dialect with line numbers (ADR 0004).
//!
//! Supported (docs/product/parity/theme-file-format.md):
//! - `key = value` where the value is double-quoted, single-quoted or unquoted (rest of the line,
//!   trimmed); quoted values may span several lines;
//! - `key[] = value` (list) and `key[name] = value` (map entry);
//! - `[section]` and `[section alias]` headers, where the section may be a class name with `\`;
//! - blank lines and comment lines starting with `;` or `#`.
//!
//! Anything else is an error that names the line and what was found.

use std::fmt;

use serde::Serialize;

/// How a value was written, kept so later stages can tell `"10"` from `10`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quote {
    None,
    Double,
    Single,
}

/// One scalar value with its position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Scalar {
    pub value: String,
    pub quote: Quote,
    pub line: usize,
}

/// A setting value: a scalar, or the entries of `key[] = …` / `key[name] = …` lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Value {
    Scalar(Scalar),
    List(Vec<(Option<String>, Scalar)>),
}

impl Value {
    /// The scalar's text, if this is a scalar.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Scalar(scalar) => Some(&scalar.value),
            Value::List(_) => None,
        }
    }
}

/// `key = value` with the line where the key appears.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub key: String,
    pub value: Value,
    pub line: usize,
}

/// A `[name]` or `[name alias]` section and its entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    pub name: String,
    pub alias: Option<String>,
    pub line: usize,
    pub entries: Vec<Entry>,
}

impl Section {
    /// The name templates use for this section: the alias when given, else the name.
    pub fn handle(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.name)
    }
}

/// A parsed settings section: root entries, then named sections in file order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Ini {
    pub root: Vec<Entry>,
    pub sections: Vec<Section>,
}

impl Ini {
    /// The root value of `key`, if any.
    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.root.iter().find(|entry| entry.key == key)
    }
}

/// A line that does not fit the grammar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniError {
    /// 1-based line number within the file (not within the section).
    pub line: usize,
    pub message: String,
}

impl fmt::Display for IniError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// Parses `text`, whose first line is line `first_line` of the file.
pub fn parse(text: &str, first_line: usize) -> Result<Ini, IniError> {
    let mut ini = Ini::default();
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        let line_no = first_line + index;
        let raw = lines[index];
        let line = raw.trim();
        index += 1;
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            ini.sections.push(parse_header(line, line_no)?);
            continue;
        }
        let Some((key_part, value_part)) = line.split_once('=') else {
            return Err(IniError {
                line: line_no,
                message: format!("expected `key = value` or `[section]`, found `{line}`"),
            });
        };
        let (key, index_key) = parse_key(key_part.trim(), line, line_no)?;
        let (scalar, consumed) = parse_value(value_part, &lines[index..], line_no)?;
        index += consumed;
        let entries = match ini.sections.last_mut() {
            Some(section) => &mut section.entries,
            None => &mut ini.root,
        };
        insert(entries, key, index_key, scalar, line_no);
    }
    Ok(ini)
}

fn parse_header(line: &str, line_no: usize) -> Result<Section, IniError> {
    let inner = line
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .map(str::trim)
        .filter(|inner| !inner.is_empty())
        .ok_or_else(|| IniError {
            line: line_no,
            message: format!("expected `[section]` or `[section alias]`, found `{line}`"),
        })?;
    let mut parts = inner.split_whitespace();
    let name = parts.next().unwrap_or_default().to_owned();
    let alias = parts.next().map(str::to_owned);
    if parts.next().is_some()
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '\\' | '-' | '.'))
    {
        return Err(IniError {
            line: line_no,
            message: format!("expected `[section]` or `[section alias]`, found `{line}`"),
        });
    }
    Ok(Section {
        name,
        alias,
        line: line_no,
        entries: Vec::new(),
    })
}

/// `key`, `key[]` or `key[name]`.
fn parse_key(
    key: &str,
    line: &str,
    line_no: usize,
) -> Result<(String, Option<Option<String>>), IniError> {
    let invalid = || IniError {
        line: line_no,
        message: format!("expected `key = value` or `[section]`, found `{line}`"),
    };
    let (name, index) = match key.split_once('[') {
        Some((name, rest)) => {
            let inside = rest.strip_suffix(']').ok_or_else(invalid)?.trim();
            let index = if inside.is_empty() {
                None
            } else {
                Some(inside.to_owned())
            };
            (name.trim(), Some(index))
        }
        None => (key, None),
    };
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if valid {
        Ok((name.to_owned(), index))
    } else {
        Err(invalid())
    }
}

/// Parses the value after `=`; returns the scalar and how many extra lines a multi-line quoted
/// value consumed.
fn parse_value(first: &str, rest: &[&str], line_no: usize) -> Result<(Scalar, usize), IniError> {
    let trimmed = first.trim_start();
    let quote = match trimmed.chars().next() {
        Some('"') => Quote::Double,
        Some('\'') => Quote::Single,
        _ => {
            return Ok((
                Scalar {
                    value: trimmed.trim_end().to_owned(),
                    quote: Quote::None,
                    line: line_no,
                },
                0,
            ));
        }
    };
    let delimiter = if quote == Quote::Double { '"' } else { '\'' };
    let mut text = trimmed[1..].to_owned();
    let mut consumed = 0;
    loop {
        if let Some(end) = text.find(delimiter) {
            let trailing = text[end + 1..].trim();
            if !trailing.is_empty() && !trailing.starts_with(';') {
                return Err(IniError {
                    line: line_no + consumed,
                    message: format!("unexpected `{trailing}` after the closing quote"),
                });
            }
            text.truncate(end);
            return Ok((
                Scalar {
                    value: text,
                    quote,
                    line: line_no,
                },
                consumed,
            ));
        }
        let Some(next) = rest.get(consumed) else {
            return Err(IniError {
                line: line_no,
                message: format!("quoted value is never closed (missing `{delimiter}`)"),
            });
        };
        text.push('\n');
        text.push_str(next);
        consumed += 1;
    }
}

fn insert(
    entries: &mut Vec<Entry>,
    key: String,
    index: Option<Option<String>>,
    scalar: Scalar,
    line: usize,
) {
    match index {
        None => {
            if let Some(existing) = entries.iter_mut().find(|entry| entry.key == key) {
                existing.value = Value::Scalar(scalar);
                existing.line = line;
            } else {
                entries.push(Entry {
                    key,
                    value: Value::Scalar(scalar),
                    line,
                });
            }
        }
        Some(index) => match entries.iter_mut().find(|entry| entry.key == key) {
            Some(Entry {
                value: Value::List(items),
                ..
            }) => items.push((index, scalar)),
            Some(existing) => {
                existing.value = Value::List(vec![(index, scalar)]);
                existing.line = line;
            }
            None => entries.push(Entry {
                key,
                value: Value::List(vec![(index, scalar)]),
                line,
            }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(entry: &Entry) -> &Scalar {
        match &entry.value {
            Value::Scalar(scalar) => scalar,
            Value::List(_) => panic!("expected a scalar"),
        }
    }

    #[test]
    fn root_entries_keep_line_numbers_and_quotes() {
        let ini = parse("url = \"/blog\"\nlayout = 'default'\nmaxItems = 20\n", 1).unwrap();
        assert_eq!(ini.root.len(), 3);
        assert_eq!(scalar(&ini.root[0]).value, "/blog");
        assert_eq!(scalar(&ini.root[0]).quote, Quote::Double);
        assert_eq!(scalar(&ini.root[1]).quote, Quote::Single);
        assert_eq!(scalar(&ini.root[2]).value, "20");
        assert_eq!(scalar(&ini.root[2]).quote, Quote::None);
        assert_eq!(ini.root[2].line, 3);
    }

    #[test]
    fn sections_with_alias_and_class_names() {
        let ini = parse(
            "title = \"Blog\"\n\n[blogPosts posts]\npostsPerPage = 10\npageNumber = {{ :page }}\n[October\\Demo\\Components\\Todo todoA]\nmaxItems = 5\n",
            1,
        )
        .unwrap();
        assert_eq!(ini.sections.len(), 2);
        let posts = &ini.sections[0];
        assert_eq!(
            (posts.name.as_str(), posts.alias.as_deref(), posts.line),
            ("blogPosts", Some("posts"), 3)
        );
        assert_eq!(posts.handle(), "posts");
        assert_eq!(scalar(&posts.entries[1]).value, "{{ :page }}");
        assert_eq!(posts.entries[1].line, 5);
        assert_eq!(ini.sections[1].name, "October\\Demo\\Components\\Todo");
        assert_eq!(ini.sections[1].handle(), "todoA");
    }

    #[test]
    fn lists_and_maps() {
        let ini = parse(
            "tags[] = \"a\"\ntags[] = b\nmeta[robots] = \"noindex\"\n",
            1,
        )
        .unwrap();
        match &ini.get("tags").unwrap().value {
            Value::List(items) => {
                assert_eq!(items.len(), 2);
                assert_eq!(items[1].1.value, "b");
            }
            Value::Scalar(_) => panic!("expected list"),
        }
        match &ini.get("meta").unwrap().value {
            Value::List(items) => assert_eq!(items[0].0.as_deref(), Some("robots")),
            Value::Scalar(_) => panic!("expected map"),
        }
    }

    #[test]
    fn multi_line_quoted_value() {
        let ini = parse("description = \"first\nsecond\"\nurl = \"/\"\n", 4).unwrap();
        assert_eq!(
            scalar(ini.get("description").unwrap()).value,
            "first\nsecond"
        );
        assert_eq!(ini.get("url").unwrap().line, 6);
    }

    #[test]
    fn comments_and_blank_lines_are_ignored() {
        let ini = parse("; comment\n# also\n\nurl = \"/\" ; trailing\n", 1).unwrap();
        assert_eq!(ini.root.len(), 1);
        assert_eq!(scalar(&ini.root[0]).value, "/");
    }

    #[test]
    fn malformed_line_reports_line_and_text() {
        let error = parse("url = \"/\"\ntitle blog\n", 1).unwrap_err();
        assert_eq!(error.line, 2);
        assert_eq!(
            error.message,
            "expected `key = value` or `[section]`, found `title blog`"
        );
    }

    #[test]
    fn unclosed_quote_is_an_error() {
        let error = parse("title = \"never closed\n", 1).unwrap_err();
        assert_eq!(error.line, 1);
        assert!(error.message.contains("never closed"));
    }

    #[test]
    fn bad_header_is_an_error() {
        assert_eq!(parse("[a b c]\n", 7).unwrap_err().line, 7);
        assert!(parse("[]\n", 1).is_err());
    }
}
