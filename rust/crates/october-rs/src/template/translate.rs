//! The translation pass: October tags become MiniJinja syntax that calls October RS functions.
//! See the mapping table in ADR 0006 and the cases in `docs/product/parity/twig-tags.md`.

use std::ops::Range;

use super::expr::{self, Kind, rewrite, split_args, strip_trailing_flag};
use super::lexer::{Token, TokenKind, lex, tag_name};
use super::{Diagnostic, Segment, SourceMap, Status, Translation, line_starts, position_of};

/// Twig and Jinja tags that need at most an expression rewrite.
const SHARED_TAGS: &[&str] = &[
    "do",
    "if",
    "else",
    "endif",
    "endfor",
    "set",
    "endset",
    "block",
    "endblock",
    "extends",
    "macro",
    "endmacro",
    "import",
    "from",
    "filter",
    "endfilter",
    "with",
    "endwith",
    "endautoescape",
    "raw",
    "endraw",
    "endverbatim",
];

/// Tags October or Twig themes may use that October RS does not translate yet, with the reason.
fn unsupported_reason(name: &str) -> Option<&'static str> {
    Some(match name {
        "ajaxPartial" | "endajaxPartial" => "AJAX partials arrive with the AJAX framework (F08)",
        "props" => "`{% props %}` is not supported yet",
        "default" => "`{% default %}` inside `{% put %}` is not supported yet",
        "cache" | "endcache" => "`{% cache %}` is not supported yet",
        "spaceless" | "endspaceless" => "`{% spaceless %}` is not translated",
        "apply" | "endapply" => "`{% apply %}` is not translated",
        "embed" | "endembed" => "`{% embed %}` is not translated",
        "sandbox" | "endsandbox" | "use" | "deprecated" | "guard" | "endguard" | "types" => {
            "this Twig tag is not translated"
        }
        _ => return None,
    })
}

#[derive(Debug)]
enum Open {
    Put,
    Placeholder,
    Flash,
    Partial { include: String },
}

impl Open {
    fn tag(&self) -> &'static str {
        match self {
            Self::Put => "put",
            Self::Placeholder => "placeholder",
            Self::Flash => "flash",
            Self::Partial { .. } => "partial",
        }
    }
}

struct Pass<'a> {
    markup: &'a str,
    lines: Vec<usize>,
    first_line: usize,
    output: String,
    segments: Vec<Segment>,
    diagnostics: Vec<Diagnostic>,
    stack: Vec<(Open, usize)>,
    bodies: usize,
}

/// Translates the markup section of a template. `first_line` is the file line of the markup's
/// first line (diagnostics use file lines).
pub fn translate(markup: &str, first_line: usize) -> Translation {
    let (tokens, errors) = lex(markup);
    let mut pass = Pass {
        markup,
        lines: line_starts(markup),
        first_line: first_line.max(1),
        output: String::with_capacity(markup.len() + markup.len() / 8),
        segments: Vec::with_capacity(tokens.len()),
        diagnostics: Vec::new(),
        stack: Vec::new(),
        bodies: 0,
    };
    for error in errors {
        pass.diagnose(error.offset, "syntax", Status::Unsupported, error.message);
    }
    for token in &tokens {
        match token.kind {
            TokenKind::Text | TokenKind::Comment | TokenKind::Raw => pass.copy(token.span.clone()),
            TokenKind::Var => pass.expression_block(token, token.inner.start),
            TokenKind::Tag => pass.tag(token),
        }
    }
    while let Some((open, offset)) = pass.stack.pop() {
        let message = format!("`{{% {} %}}` is never closed", open.tag());
        pass.diagnose(offset, open.tag(), Status::Unsupported, message);
    }
    pass.diagnostics.sort_by_key(|d| (d.line, d.column));
    let output_lines = line_starts(&pass.output);
    Translation {
        map: SourceMap {
            segments: pass.segments,
            input_lines: pass.lines,
            output_lines,
            first_line: pass.first_line,
        },
        source: pass.output,
        diagnostics: pass.diagnostics,
        markup: markup.to_owned(),
    }
}

impl Pass<'_> {
    fn diagnose(&mut self, offset: usize, construct: &str, status: Status, reason: String) {
        let (line, column) = position_of(self.markup, &self.lines, offset);
        self.diagnostics.push(Diagnostic {
            line: line + self.first_line - 1,
            column,
            construct: construct.to_owned(),
            status,
            reason,
        });
    }

    fn copy(&mut self, input: Range<usize>) {
        let start = self.output.len();
        self.output.push_str(&self.markup[input.clone()]);
        self.segments.push(Segment {
            output: start..self.output.len(),
            input,
            rewritten: false,
        });
    }

    fn emit(&mut self, input: Range<usize>, text: &str) {
        let start = self.output.len();
        self.output.push_str(text);
        self.segments.push(Segment {
            output: start..self.output.len(),
            input,
            rewritten: true,
        });
    }

    /// Rewrites the expression from `expr_start` to the end of the token's inner text, keeping the
    /// delimiters and the tag name.
    fn expression_block(&mut self, token: &Token, expr_start: usize) {
        let source = &self.markup[expr_start..token.inner.end];
        let (rewritten, notes) = rewrite(source);
        for note in notes {
            self.diagnose(
                expr_start + note.offset,
                note.construct,
                note.status,
                note.reason,
            );
        }
        if rewritten == source {
            self.copy(token.span.clone());
        } else {
            let text = format!(
                "{}{rewritten}{}",
                &self.markup[token.span.start..expr_start],
                &self.markup[token.inner.end..token.span.end]
            );
            self.emit(token.span.clone(), &text);
        }
    }

    /// Rewrites an expression used as an argument, reporting notes at its position.
    fn expr(&mut self, source: &str, offset: usize) -> String {
        let (rewritten, notes) = rewrite(source);
        for note in notes {
            self.diagnose(
                offset + note.offset,
                note.construct,
                note.status,
                note.reason,
            );
        }
        rewritten.trim().to_owned()
    }

    /// Replaces a whole tag with generated MiniJinja, keeping its newlines and whitespace control.
    fn replace(&mut self, token: &Token, generated: String, construct: &str) {
        let text = finish(&self.markup[token.span.clone()], generated, token);
        self.emit(token.span.clone(), &text);
        if !construct.is_empty() {
            self.diagnose(
                token.span.start,
                construct,
                Status::SupportedWithRewrite,
                format!("`{{% {construct} %}}` works on October RS (translated automatically)"),
            );
        }
    }

    fn unsupported(&mut self, token: &Token, construct: &str, reason: String) {
        self.diagnose(token.span.start, construct, Status::Unsupported, reason);
        self.copy(token.span.clone());
    }

    fn tag(&mut self, token: &Token) {
        let name = tag_name(self.markup, token);
        let name_start = token.inner.start
            + (self.markup[token.inner.clone()].len()
                - self.markup[token.inner.clone()].trim_start().len());
        let rest_start = name_start + name.len();
        let rest = &self.markup[rest_start..token.inner.end];
        match name {
            "verbatim" => self.replace(token, "{% raw %}".to_owned(), "verbatim"),
            "endverbatim" => self.replace(token, "{% endraw %}".to_owned(), ""),
            "elseif" => {
                let condition = self.expr(rest, rest_start);
                self.replace(token, format!("{{% elif {condition} %}}"), "");
            }
            "for" => self.for_tag(token, rest, rest_start),
            "autoescape" => {
                let mode = rest.trim();
                if mode.is_empty() || mode.starts_with(['"', '\'']) {
                    self.replace(token, "{% autoescape true %}".to_owned(), "autoescape");
                } else {
                    self.expression_block(token, rest_start);
                }
            }
            "include" => {
                let has_word = |word: &str| {
                    expr::tokens(rest)
                        .iter()
                        .any(|t| t.kind == Kind::Name && &rest[t.range.clone()] == word)
                };
                if has_word("with") || has_word("only") {
                    self.unsupported(
                        token,
                        "include",
                        "Twig's `include … with`/`only` is not translated; use `{% partial %}`"
                            .to_owned(),
                    );
                } else {
                    self.expression_block(token, rest_start);
                }
            }
            "partial" => self.partial(token, rest, rest_start),
            "endpartial" => self.close(token, "partial", |open| match open {
                Open::Partial { include } => Some(include),
                _ => None,
            }),
            "content" => self.content(token, rest, rest_start),
            "component" => self.component(token, rest, rest_start),
            "page" => self.replace(token, "{{ __page() }}".to_owned(), "page"),
            "placeholder" => self.placeholder(token, rest, rest_start),
            "endplaceholder" => self.close(token, "placeholder", |open| {
                matches!(open, Open::Placeholder).then(|| "{% endif %}".to_owned())
            }),
            "put" => self.put(token, rest, rest_start),
            "endput" => self.close(token, "put", |open| {
                matches!(open, Open::Put).then(|| "{% endfilter %}".to_owned())
            }),
            "flash" => {
                let kind = rest.trim();
                if !kind.is_empty() && !is_identifier(kind) {
                    return self.unsupported(
                        token,
                        "flash",
                        format!("unexpected `{kind}` after `flash`"),
                    );
                }
                let argument = if kind.is_empty() {
                    String::new()
                } else {
                    format!("\"{kind}\"")
                };
                self.stack.push((Open::Flash, token.span.start));
                self.replace(
                    token,
                    format!(
                        "{{% for __flash_item in __flash({argument}) %}}{{% with type=__flash_item.type, message=__flash_item.message %}}"
                    ),
                    "flash",
                );
            }
            "endflash" => self.close(token, "flash", |open| {
                matches!(open, Open::Flash).then(|| "{% endwith %}{% endfor %}".to_owned())
            }),
            "framework" => match rest.trim() {
                "" => self.replace(token, "{{ __framework() }}".to_owned(), "framework"),
                "extras" => self.replace(
                    token,
                    "{{ __framework(\"extras\") }}".to_owned(),
                    "framework",
                ),
                other => self.unsupported(
                    token,
                    "framework",
                    format!("unexpected `{other}` after `framework`"),
                ),
            },
            "styles" | "scripts" | "meta" => {
                if rest.trim().is_empty() {
                    self.replace(token, format!("{{{{ __{name}() }}}}"), name);
                } else {
                    self.unsupported(token, name, format!("`{{% {name} %}}` takes no arguments"));
                }
            }
            _ if SHARED_TAGS.contains(&name) => self.expression_block(token, rest_start),
            _ => match unsupported_reason(name) {
                Some(reason) => self.unsupported(token, name, reason.to_owned()),
                None => self.unsupported(token, name, format!("unknown tag `{{% {name} %}}`")),
            },
        }
    }

    fn close(&mut self, token: &Token, opener: &str, output: impl FnOnce(Open) -> Option<String>) {
        let end = tag_name(self.markup, token).to_owned();
        match self.stack.pop() {
            Some((open, offset)) => {
                let found = open.tag();
                match output(open) {
                    Some(text) => self.replace(token, text, ""),
                    None => {
                        let reason = format!("`{{% {end} %}}` closes `{{% {found} %}}`");
                        // Leave the opener open is not possible any more; report both ends.
                        self.diagnose(
                            offset,
                            found,
                            Status::Unsupported,
                            format!("`{{% {found} %}}` is never closed"),
                        );
                        self.unsupported(token, &end, reason);
                    }
                }
            }
            None => self.unsupported(
                token,
                &end,
                format!("`{{% {end} %}}` without `{{% {opener} %}}`"),
            ),
        }
    }

    fn for_tag(&mut self, token: &Token, rest: &str, rest_start: usize) {
        // `for key, value in expr` → `for key, value in (expr)|__pairs` (maps and lists, as in Twig).
        let toks: Vec<_> = expr::tokens(rest)
            .into_iter()
            .filter(|t| t.kind != Kind::Space)
            .collect();
        let text = |i: usize| &rest[toks[i].range.clone()];
        let pair = toks.len() > 4
            && toks[0].kind == Kind::Name
            && text(1) == ","
            && toks[2].kind == Kind::Name
            && text(3) == "in";
        if !pair {
            return self.expression_block(token, rest_start);
        }
        let iterable_start = toks[4].range.start;
        let iterable = self.expr(&rest[iterable_start..], rest_start + iterable_start);
        let generated = format!(
            "{{% for {}, {} in ({iterable})|__pairs %}}",
            text(0),
            text(2)
        );
        self.replace(token, generated, "");
        self.diagnose(
            token.span.start,
            "for-key-value",
            Status::SupportedWithRewrite,
            "`for key, value in …` iterates maps and lists as Twig does".to_owned(),
        );
    }

    fn vars(&mut self, pairs: &[(&str, &str, usize)], base: usize) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(key, value, offset)| ((*key).to_owned(), self.expr(value, base + offset)))
            .collect()
    }

    fn partial(&mut self, token: &Token, rest: &str, rest_start: usize) {
        let args = split_args(rest);
        let (name, body) = match strip_trailing_flag(args.head, "body") {
            Some(name) => (name, true),
            None => (args.head, false),
        };
        if name.is_empty() {
            return self.unsupported(
                token,
                "partial",
                "`{% partial %}` needs a partial name".to_owned(),
            );
        }
        let name = self.expr(name, rest_start + args.head_offset);
        let mut vars = vec![("__depth".to_owned(), "__depth|default(0) + 1".to_owned())];
        vars.extend(self.vars(&args.pairs, rest_start));
        let template = format!("__partial_template({name}, __depth)");
        if body {
            let variable = format!("__body{}", self.bodies);
            self.bodies += 1;
            vars.push(("body".to_owned(), format!("{variable}|safe")));
            let include = format!("{{% endset %}}{}", include_with(&vars, &template));
            self.stack
                .push((Open::Partial { include }, token.span.start));
            self.replace(token, format!("{{% set {variable} %}}"), "partial");
        } else {
            self.replace(token, include_with(&vars, &template), "partial");
        }
    }

    fn content(&mut self, token: &Token, rest: &str, rest_start: usize) {
        let args = split_args(rest);
        if args.head.is_empty() {
            return self.unsupported(
                token,
                "content",
                "`{% content %}` needs a file name".to_owned(),
            );
        }
        let name = self.expr(args.head, rest_start + args.head_offset);
        let vars = self.vars(&args.pairs, rest_start);
        let generated = if vars.is_empty() {
            format!("{{{{ __content({name}) }}}}")
        } else {
            format!("{{{{ __content({name}, {}) }}}}", map_literal(&vars))
        };
        self.replace(token, generated, "content");
    }

    fn component(&mut self, token: &Token, rest: &str, rest_start: usize) {
        let args = split_args(rest);
        if args.head.is_empty() {
            return self.unsupported(
                token,
                "component",
                "`{% component %}` needs a component alias".to_owned(),
            );
        }
        let alias = self.expr(args.head, rest_start + args.head_offset);
        let vars = self.vars(&args.pairs, rest_start);
        let generated = format!(
            "{{% with __SELF__=__component({alias}, {}) %}}{{% include __component_template({alias}) %}}{{% endwith %}}",
            map_literal(&vars)
        );
        self.replace(token, generated, "component");
    }

    fn placeholder(&mut self, token: &Token, rest: &str, _rest_start: usize) {
        let args = split_args(rest);
        let words: Vec<&str> = args.head.split_whitespace().collect();
        let name = words.first().map(|w| w.trim_matches(['"', '\'']));
        let (Some(name), true) = (name, words.len() <= 2) else {
            return self.unsupported(
                token,
                "placeholder",
                format!("cannot read `{{% placeholder{rest}%}}`"),
            );
        };
        if !is_identifier(name) || words.get(1).is_some_and(|w| *w != "default") {
            return self.unsupported(
                token,
                "placeholder",
                format!("cannot read `{{% placeholder{rest}%}}`"),
            );
        }
        // `title=` and `type=` describe the placeholder for editors; they do not change output.
        if words.len() == 2 {
            self.stack.push((Open::Placeholder, token.span.start));
            self.replace(
                token,
                format!("{{% if __has_placeholder(\"{name}\") %}}{{{{ __placeholder(\"{name}\") }}}}{{% else %}}"),
                "placeholder",
            );
        } else {
            self.replace(
                token,
                format!("{{{{ __placeholder(\"{name}\") }}}}"),
                "placeholder",
            );
        }
    }

    fn put(&mut self, token: &Token, rest: &str, rest_start: usize) {
        let args = split_args(rest);
        if args.head.is_empty() && args.pairs.len() == 1 {
            // `{% put activeNav = 'home' %}` sets a placeholder to a value.
            let (name, value, offset) = args.pairs[0];
            let value = self.expr(value, rest_start + offset);
            return self.replace(
                token,
                format!("{{{{ __put_value(\"{name}\", {value}) }}}}"),
                "put",
            );
        }
        let words: Vec<&str> = args.head.split_whitespace().collect();
        let modifier = match words.as_slice() {
            [name] if is_identifier(name) => None,
            [name, modifier @ ("replace" | "once")] if is_identifier(name) => Some(*modifier),
            _ => {
                return self.unsupported(token, "put", format!("cannot read `{{% put{rest}%}}`"));
            }
        };
        if !args.pairs.is_empty() {
            return self.unsupported(token, "put", format!("cannot read `{{% put{rest}%}}`"));
        }
        let name = words[0];
        let filter = match modifier {
            Some(modifier) => format!("__put(\"{name}\", \"{modifier}\")"),
            None => format!("__put(\"{name}\")"),
        };
        self.stack.push((Open::Put, token.span.start));
        self.replace(token, format!("{{% filter {filter} %}}"), "put");
    }
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn include_with(vars: &[(String, String)], template: &str) -> String {
    if vars.is_empty() {
        format!("{{% include {template} %}}")
    } else {
        let assignments: Vec<String> = vars.iter().map(|(k, v)| format!("{k}={v}")).collect();
        format!(
            "{{% with {} %}}{{% include {template} %}}{{% endwith %}}",
            assignments.join(", ")
        )
    }
}

fn map_literal(vars: &[(String, String)]) -> String {
    let entries: Vec<String> = vars.iter().map(|(k, v)| format!("\"{k}\": {v}")).collect();
    format!("{{{}}}", entries.join(", "))
}

/// Gives `generated` the original tag's newlines (before its last closing delimiter) and its
/// whitespace-control markers.
fn finish(original: &str, mut generated: String, token: &Token) -> String {
    let missing = original
        .matches('\n')
        .count()
        .saturating_sub(generated.matches('\n').count());
    let closer = generated.len() - 2;
    if missing > 0 {
        generated.insert_str(closer, &"\n".repeat(missing));
    }
    if token.trim_right {
        let closer = generated.len() - 2;
        generated.insert(closer, '-');
    }
    if token.trim_left {
        generated.insert(2, '-');
    }
    // Twig drops the first newline after `%}`; MiniJinja's trim_blocks does the same after `%}` and
    // `#}` but not after `}}`, so a tag that became `{{ … }}` gets an empty comment.
    if generated.ends_with("}}") && !token.trim_right {
        generated.push_str("{##}");
    }
    generated
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(markup: &str) -> String {
        translate(markup, 1).source
    }

    fn statuses(markup: &str) -> Vec<(usize, String, &'static str)> {
        translate(markup, 1)
            .diagnostics
            .into_iter()
            .map(|d| (d.line, d.construct, d.status.as_str()))
            .collect()
    }

    #[test]
    fn partial_forms() {
        assert_eq!(
            out(r#"{% partial "card" %}"#),
            r#"{% with __depth=__depth|default(0) + 1 %}{% include __partial_template("card", __depth) %}{% endwith %}"#
        );
        assert_eq!(
            out(r#"{% partial "card" post=post title="Hi" %}"#),
            r#"{% with __depth=__depth|default(0) + 1, post=post, title="Hi" %}{% include __partial_template("card", __depth) %}{% endwith %}"#
        );
        assert_eq!(
            out("{% partial name ~ '-x' items={a: 1} %}"),
            r#"{% with __depth=__depth|default(0) + 1, items={"a": 1} %}{% include __partial_template(name ~ '-x', __depth) %}{% endwith %}"#
        );
        assert_eq!(
            out(r#"{% partial "card" body x=1 %}<b>{{ y }}</b>{% endpartial %}"#),
            r#"{% set __body0 %}<b>{{ y }}</b>{% endset %}{% with __depth=__depth|default(0) + 1, x=1, body=__body0|safe %}{% include __partial_template("card", __depth) %}{% endwith %}"#
        );
    }

    #[test]
    fn content_component_page() {
        assert_eq!(
            out(r#"{% content "about.htm" %}"#),
            r#"{{ __content("about.htm") }}{##}"#
        );
        assert_eq!(
            out(r#"{% content "welcome.htm" name="John" %}"#),
            r#"{{ __content("welcome.htm", {"name": "John"}) }}{##}"#
        );
        assert_eq!(
            out(r#"{% component "posts" postsPerPage=5 %}"#),
            r#"{% with __SELF__=__component("posts", {"postsPerPage": 5}) %}{% include __component_template("posts") %}{% endwith %}"#
        );
        assert_eq!(out("{% page %}"), "{{ __page() }}{##}");
    }

    #[test]
    fn placeholder_and_put_forms() {
        assert_eq!(
            out("{% placeholder sidebar %}"),
            r#"{{ __placeholder("sidebar") }}{##}"#
        );
        assert_eq!(
            out(r#"{% placeholder sidebar title="Side" type="html" %}"#),
            r#"{{ __placeholder("sidebar") }}{##}"#
        );
        assert_eq!(
            out("{% placeholder sidebar default %}<p>d</p>{% endplaceholder %}"),
            r#"{% if __has_placeholder("sidebar") %}{{ __placeholder("sidebar") }}{% else %}<p>d</p>{% endif %}"#
        );
        assert_eq!(
            out("{% put scripts %}<script></script>{% endput %}"),
            r#"{% filter __put("scripts") %}<script></script>{% endfilter %}"#
        );
        assert_eq!(
            out("{% put scripts replace %}x{% endput %}"),
            r#"{% filter __put("scripts", "replace") %}x{% endfilter %}"#
        );
        assert_eq!(
            out("{% put activeNav = 'home' %}"),
            r#"{{ __put_value("activeNav", 'home') }}{##}"#
        );
    }

    #[test]
    fn framework_assets_flash() {
        assert_eq!(
            out("{% framework %}{% framework extras %}"),
            r#"{{ __framework() }}{##}{{ __framework("extras") }}{##}"#
        );
        assert_eq!(
            out("{% styles %}{% scripts %}{% meta %}"),
            "{{ __styles() }}{##}{{ __scripts() }}{##}{{ __meta() }}{##}"
        );
        assert_eq!(
            out("{% flash success %}<p>{{ message }}</p>{% endflash %}"),
            r#"{% for __flash_item in __flash("success") %}{% with type=__flash_item.type, message=__flash_item.message %}<p>{{ message }}</p>{% endwith %}{% endfor %}"#
        );
        assert!(
            out("{% flash %}x{% endflash %}").starts_with("{% for __flash_item in __flash() %}")
        );
    }

    #[test]
    fn twig_dialect() {
        assert_eq!(
            out("{% verbatim %}{% page %}{% endverbatim %}"),
            "{% raw %}{% page %}{% endraw %}"
        );
        assert_eq!(
            out("{% if a %}1{% elseif b %}2{% endif %}"),
            "{% if a %}1{% elif b %}2{% endif %}"
        );
        assert_eq!(
            out("{% for k, v in map %}{% endfor %}"),
            "{% for k, v in (map)|__pairs %}{% endfor %}"
        );
        assert_eq!(
            out("{% for v in list %}{% endfor %}"),
            "{% for v in list %}{% endfor %}"
        );
        assert_eq!(
            out("{{ x is empty ? 1 : 2 }}"),
            "{{ (1 if x is empty else 2) }}"
        );
        assert_eq!(
            out("{% do items.push(1) %}"),
            "{% do items.push(1) %}",
            "`do` is shared"
        );
        assert_eq!(out("{{ {a: 1}|length }}"), r#"{{ {"a": 1}|length }}"#);
        assert_eq!(
            out("{% autoescape 'html' %}x{% endautoescape %}"),
            "{% autoescape true %}x{% endautoescape %}"
        );
    }

    #[test]
    fn newlines_and_whitespace_control_are_kept() {
        let markup = "a\n{%- partial \"card\"\n    post=post\n    n=2 -%}\nb";
        let translated = out(markup);
        assert_eq!(translated.lines().count(), markup.lines().count());
        assert!(
            translated.starts_with("a\n{%- with __depth=__depth|default(0) + 1, post=post, n=2 %}")
        );
        assert!(
            translated.ends_with("{% endwith \n\n-%}\nb"),
            "{translated}"
        );
    }

    #[test]
    fn strings_comments_and_verbatim_are_not_rewritten() {
        for markup in [
            r#"{{ "{% page %}" }}"#,
            "{# {% page %} {{ a ?? b }} #}",
            "{% raw %}{% partial 'x' %}{% endraw %}",
            "<p>{ title: x }</p>",
        ] {
            assert_eq!(out(markup), markup);
        }
    }

    #[test]
    fn diagnostics() {
        assert_eq!(
            statuses("a\n{% spaceless %}\n<b> x </b>\n{% endspaceless %}"),
            vec![
                (2, "spaceless".to_owned(), "unsupported"),
                (4, "endspaceless".to_owned(), "unsupported"),
            ]
        );
        assert_eq!(out("a\n{% spaceless %}\nb"), "a\n{% spaceless %}\nb");
        assert_eq!(
            statuses("{% partial 'a' %}\n{% bogus %}"),
            vec![
                (1, "partial".to_owned(), "supported-with-rewrite"),
                (2, "bogus".to_owned(), "unsupported"),
            ]
        );
        assert_eq!(
            statuses("{% put x %}")[1],
            (1, "put".to_owned(), "unsupported")
        );
        assert_eq!(statuses("{% endput %}")[0].2, "unsupported");
        assert_eq!(statuses("{% put a %}{% endflash %}").len(), 3);
        let translation = translate("\n\n{{ a ?? b }}", 10);
        assert_eq!(translation.diagnostics[0].line, 12);
        assert_eq!(translation.diagnostics[0].column, 6);
    }

    #[test]
    fn source_map_points_into_the_original() {
        let markup = "<p>{% partial \"card\" n=1 %} {{ x }}</p>";
        let translation = translate(markup, 5);
        let x = translation.source.find("{{ x }}").unwrap_or(0);
        let column = translation.source[..x].chars().count() + 1;
        assert_eq!(
            translation.original_position(1, column),
            (5, markup.find("{{ x").unwrap_or(0) + 1)
        );
        assert_eq!(translation.original_position(1, 10), (5, 4));
        assert_eq!(translation.original_line(1), 5);
    }
}
