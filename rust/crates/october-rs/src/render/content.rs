//! Content blocks (`content/*.htm|md|txt`): October's `{name}` variables, Markdown to HTML, text
//! escaped. Content files are not Twig (ADR 0006).

use std::collections::BTreeMap;

use crate::template::twig::escape_html;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Html,
    Markdown,
    Text,
}

impl Format {
    pub fn of(name: &str) -> Format {
        match name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
        {
            Some(ext) if ext == "md" => Format::Markdown,
            Some(ext) if ext == "txt" => Format::Text,
            _ => Format::Html,
        }
    }
}

/// Renders a content file to HTML. `{name}` is replaced with the escaped variable; unknown names
/// and other braces are left as written (UNVERIFIED against October, F06).
pub fn render(text: &str, format: Format, vars: &BTreeMap<String, String>) -> String {
    match format {
        Format::Html => substitute(text, vars, true),
        Format::Markdown => {
            let source = substitute(text, vars, true);
            let mut html = String::with_capacity(source.len() + source.len() / 4);
            pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new(&source));
            // October v4 prints Markdown content without a trailing newline (OBSERVED,
            // fixtures rendering/about).
            html.truncate(html.trim_end_matches('\n').len());
            html
        }
        Format::Text => escape_html(&substitute(text, vars, false)),
    }
}

/// Markdown whose raw HTML (blocks and inline tags) is printed as text, for untrusted input.
pub fn markdown_safe(source: &str) -> String {
    use pulldown_cmark::{Event, Parser};
    let events = Parser::new(source).map(|event| match event {
        Event::Html(html) | Event::InlineHtml(html) => Event::Text(html),
        other => other,
    });
    let mut html = String::with_capacity(source.len() + source.len() / 4);
    pulldown_cmark::html::push_html(&mut html, events);
    html.truncate(html.trim_end_matches('\n').len());
    html
}

fn substitute(text: &str, vars: &BTreeMap<String, String>, escape: bool) -> String {
    if vars.is_empty() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let name_len = after
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = &after[..name_len];
        match (after[name_len..].starts_with('}'), vars.get(name)) {
            (true, Some(value)) if !name.is_empty() => {
                if escape {
                    out.push_str(&escape_html(value));
                } else {
                    out.push_str(value);
                }
                rest = &after[name_len + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn formats() {
        assert_eq!(Format::of("about.htm"), Format::Html);
        assert_eq!(Format::of("intro.MD"), Format::Markdown);
        assert_eq!(Format::of("note.txt"), Format::Text);
    }

    #[test]
    fn html_with_variables() {
        let v = vars(&[("name", "<John>")]);
        assert_eq!(
            render("<p>Hello {name}, {missing} { name }</p>", Format::Html, &v),
            "<p>Hello &lt;John&gt;, {missing} { name }</p>"
        );
    }

    #[test]
    fn markdown_safe_escapes_raw_html() {
        assert_eq!(
            markdown_safe("**b** <script>x</script>\n\n<div>y</div>"),
            "<p><strong>b</strong> &lt;script&gt;x&lt;/script&gt;</p>\n&lt;div&gt;y&lt;/div&gt;"
        );
    }

    #[test]
    fn markdown_and_text() {
        assert_eq!(
            render(
                "# Hi {name}\n\n*a*",
                Format::Markdown,
                &vars(&[("name", "Ann")])
            ),
            "<h1>Hi Ann</h1>\n<p><em>a</em></p>"
        );
        assert_eq!(
            render("a < b & c", Format::Text, &vars(&[])),
            "a &lt; b &amp; c"
        );
    }
}
