//! October Twig → MiniJinja translation (F03, ADR 0006).
//!
//! [`translate`] is a pure function: markup in, MiniJinja source + source map + diagnostics out.
//! The output has exactly as many lines as the input, so line N of a MiniJinja error is line N of
//! the markup. [`twig::configure`] installs the Twig-compatible filters, tests and output formatting
//! the translated source relies on; F05 adds the October functions (`__partial_template`, `__put`, …).

pub mod date;
mod expr;
pub mod filters;
mod lexer;
mod operators;
mod translate;
pub mod twig;

use std::ops::Range;

use serde::Serialize;

pub use translate::translate;

/// How October RS handles a construct (the `compat:check` vocabulary, ADR 0012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Supported,
    SupportedWithRewrite,
    Unsupported,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Supported => "supported",
            Self::SupportedWithRewrite => "supported-with-rewrite",
            Self::Unsupported => "unsupported",
        }
    }
}

/// One finding of the translator, positioned in the original file (1-based line and column).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub line: usize,
    pub column: usize,
    pub construct: String,
    pub status: Status,
    pub reason: String,
}

/// A piece of the output and the piece of the input it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Segment {
    output: Range<usize>,
    input: Range<usize>,
    rewritten: bool,
}

/// Maps positions in the translated source back to the markup.
#[derive(Debug, Clone, Default)]
pub struct SourceMap {
    segments: Vec<Segment>,
    input_lines: Vec<usize>,
    output_lines: Vec<usize>,
    first_line: usize,
}

fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}

/// Byte offset of a 1-based line/column (columns count characters).
fn offset_of(text: &str, starts: &[usize], line: usize, column: usize) -> usize {
    let Some(&start) = starts.get(line.saturating_sub(1)) else {
        return text.len();
    };
    text[start..]
        .char_indices()
        .take_while(|(_, c)| *c != '\n')
        .nth(column.saturating_sub(1))
        .map_or_else(
            || {
                text[start..]
                    .find('\n')
                    .map_or(text.len(), |end| start + end)
            },
            |(i, _)| start + i,
        )
}

/// 1-based line/column of a byte offset.
fn position_of(text: &str, starts: &[usize], offset: usize) -> (usize, usize) {
    let line = starts.partition_point(|&s| s <= offset).max(1);
    let start = starts[line - 1];
    let column = text[start..offset.min(text.len())].chars().count() + 1;
    (line, column)
}

impl SourceMap {
    /// The file line and column of a 1-based output line and column. Inside a rewritten construct
    /// the position is the start of the original construct.
    pub fn original(
        &self,
        translated: &str,
        markup: &str,
        line: usize,
        column: usize,
    ) -> (usize, usize) {
        let offset = offset_of(translated, &self.output_lines, line, column);
        let input = match self
            .segments
            .iter()
            .find(|s| s.output.start <= offset && offset < s.output.end)
        {
            Some(segment) if !segment.rewritten => {
                segment.input.start + (offset - segment.output.start)
            }
            Some(segment) => segment.input.start,
            None => markup.len(),
        };
        let (line, column) = position_of(markup, &self.input_lines, input);
        (line + self.first_line - 1, column)
    }
}

/// The result of [`translate`].
#[derive(Debug, Clone)]
pub struct Translation {
    pub source: String,
    pub diagnostics: Vec<Diagnostic>,
    pub map: SourceMap,
    markup: String,
}

impl Translation {
    /// The file line of a 1-based line of the translated source.
    pub fn original_line(&self, line: usize) -> usize {
        line + self.map.first_line - 1
    }

    /// File line and column of a 1-based position in the translated source.
    pub fn original_position(&self, line: usize, column: usize) -> (usize, usize) {
        self.map.original(&self.source, &self.markup, line, column)
    }

    /// `pages/home.htm:12: <detail>` for a MiniJinja error raised while compiling or rendering the
    /// translated source of `file`.
    pub fn describe_error(&self, file: &str, error: &minijinja::Error) -> String {
        let detail = error
            .detail()
            .map_or_else(|| error.kind().to_string(), str::to_owned);
        match error.line() {
            Some(line) => format!("{file}:{}: {detail}", self.original_line(line)),
            None => format!("{file}: {detail}"),
        }
    }

    pub fn unsupported(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.status == Status::Unsupported)
    }
}

/// Reads a theme template and translates its markup section; returns the path relative to the theme.
/// Content files are not Twig (October renders them with its own `{var}` syntax), so they are refused.
pub fn translate_file(
    file: &std::path::Path,
) -> Result<(String, Translation), crate::theme::ThemeError> {
    use crate::theme::{Kind, ThemeError, inspect::locate, read_template};
    let (kind, path, relative) = locate(file)?;
    if kind == Kind::Content {
        return Err(ThemeError::Io {
            file: relative,
            message: "content files are not Twig templates; only layouts, pages and partials are translated".to_owned(),
        });
    }
    let name = relative
        .split_once('/')
        .map_or(relative.as_str(), |(_, name)| name)
        .to_owned();
    let template = read_template(&path, kind, &relative, &name)?;
    let sections = &template.sections;
    Ok((
        relative,
        translate(&sections.markup, sections.markup_first_line),
    ))
}
