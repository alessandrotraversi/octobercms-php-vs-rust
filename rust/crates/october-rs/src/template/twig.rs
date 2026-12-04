//! Twig behavior that translated templates rely on: `|raw`, `|date`, `is empty`, `__pairs` (for
//! `for key, value in …`) and Twig's output formatting (ADR 0006 points 3 and 6).

use minijinja::value::{Value, ValueKind};
use minijinja::{AutoEscape, Environment, Error, ErrorKind, Output, State};

/// Installs the Twig compatibility layer on an environment.
pub fn configure(env: &mut Environment<'_>) {
    env.set_formatter(format);
    env.add_filter("raw", raw);
    env.add_filter("__pairs", pairs);
    env.add_test("empty", is_empty);
    env.add_filter("date", date);
}

/// Twig's `|date(format)`: strings in ISO/SQL form or Unix seconds; `null` and `"now"` are now.
fn date(value: Value, format: Option<String>) -> Result<String, Error> {
    let seconds = match value.kind() {
        ValueKind::Undefined | ValueKind::None => now(),
        ValueKind::Number => i64::try_from(value.clone())?,
        _ => {
            let text = value.to_string();
            if text == "now" {
                now()
            } else {
                super::date::parse(&text).ok_or_else(|| {
                    Error::new(
                        ErrorKind::InvalidOperation,
                        format!("cannot read `{text}` as a date"),
                    )
                })?
            }
        }
    };
    Ok(super::date::format(
        seconds,
        format.as_deref().unwrap_or(super::date::DEFAULT_FORMAT),
    ))
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Twig output: `true` → `1`, `false`/`null` → empty, `1.0` → `1`, and HTML escaping of exactly
/// `& < > " '` (PHP `htmlspecialchars` with `ENT_QUOTES`).
fn format(out: &mut Output, state: &mut State, value: &Value) -> Result<(), Error> {
    let text = match value.kind() {
        ValueKind::Undefined | ValueKind::None => return Ok(()),
        ValueKind::Bool => {
            let text = if value.is_true() { "1" } else { "" };
            return out.write_str(text).map_err(Error::from);
        }
        ValueKind::Number => {
            let text = value.to_string();
            match text.strip_suffix(".0") {
                Some(integer) => integer.to_owned(),
                None => text,
            }
        }
        _ => value.to_string(),
    };
    if value.is_safe() || !matches!(state.auto_escape(), AutoEscape::Html) {
        return out.write_str(&text).map_err(Error::from);
    }
    out.write_str(&escape_html(&text)).map_err(Error::from)
}

pub fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + text.len() / 8);
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#039;"),
            _ => escaped.push(c),
        }
    }
    escaped
}

/// `|raw`: marks a value as safe HTML.
fn raw(value: Value) -> Value {
    match value.kind() {
        ValueKind::Undefined | ValueKind::None => Value::from_safe_string(String::new()),
        _ if value.is_safe() => value,
        _ => Value::from_safe_string(value.to_string()),
    }
}

/// Twig's `empty` test: null, `false`, `''`, and empty arrays are empty; `0` and `'0'` are not.
fn is_empty(value: Value) -> bool {
    match value.kind() {
        ValueKind::Undefined | ValueKind::None => true,
        ValueKind::Bool => !value.is_true(),
        ValueKind::String => value.as_str() == Some(""),
        ValueKind::Seq | ValueKind::Map | ValueKind::Iterable => value.len() == Some(0),
        _ => false,
    }
}

/// `[key, value]` pairs: map keys in order, or list indexes from 0, as Twig's `for k, v in x`.
fn pairs(value: Value) -> Result<Value, Error> {
    match value.kind() {
        ValueKind::Undefined | ValueKind::None => Ok(Value::from(Vec::<Value>::new())),
        ValueKind::Map => {
            let mut out = Vec::new();
            for key in value.try_iter()? {
                let item = value.get_item(&key)?;
                out.push(Value::from(vec![key, item]));
            }
            Ok(Value::from(out))
        }
        ValueKind::Seq | ValueKind::Iterable => Ok(Value::from(
            value
                .try_iter()?
                .enumerate()
                .map(|(index, item)| Value::from(vec![Value::from(index), item]))
                .collect::<Vec<_>>(),
        )),
        kind => Err(Error::new(
            ErrorKind::InvalidOperation,
            format!("cannot iterate over a {kind} with `for key, value in …`"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use minijinja::context;

    use super::*;

    fn render(source: &str, ctx: Value) -> String {
        let mut env = Environment::new();
        configure(&mut env);
        env.add_template_owned("t.htm", source.to_owned())
            .and_then(|()| env.get_template("t.htm")?.render(ctx))
            .unwrap_or_else(|error| format!("ERROR: {error}"))
    }

    #[test]
    fn output_matches_twig() {
        let ctx = context! { html => "<a href=\"x\">'&'</a>" };
        assert_eq!(
            render("{{ html }}|{{ html|raw }}", ctx),
            "&lt;a href=&quot;x&quot;&gt;&#039;&amp;&#039;&lt;/a&gt;|<a href=\"x\">'&'</a>"
        );
        assert_eq!(
            render(
                "[{{ true }}][{{ false }}][{{ none }}][{{ missing }}][{{ 2.0 }}][{{ 2.5 }}]",
                context! {}
            ),
            "[1][][][][2][2.5]"
        );
    }

    #[test]
    fn empty_test_matches_twig() {
        let ctx = context! { zero => 0, zs => "0", e => "", list => Vec::<i32>::new(), map => context! {}, f => false, n => () };
        assert_eq!(
            render(
                "{{ zero is empty }}{{ zs is empty }}|{{ e is empty }}{{ list is empty }}{{ map is empty }}{{ f is empty }}{{ n is empty }}{{ missing is empty }}|{{ 'x' is not empty }}",
                ctx
            ),
            "|111111|1"
        );
    }

    #[test]
    fn pairs_over_maps_and_lists() {
        let ctx = context! { list => vec!["a", "b"] };
        assert_eq!(
            render(
                "{% for k, v in ({'b': 1, 'a': 2})|__pairs %}{{ k }}={{ v }};{% endfor %}",
                ctx.clone()
            ),
            "b=1;a=2;"
        );
        assert_eq!(
            render(
                "{% for i, v in (list)|__pairs %}{{ i }}{{ v }}{% endfor %}",
                ctx
            ),
            "0a1b"
        );
        assert_eq!(
            render(
                "{% for k, v in (missing)|__pairs %}x{% else %}none{% endfor %}",
                context! {}
            ),
            "none"
        );
        assert!(
            render("{% for k, v in (3)|__pairs %}{% endfor %}", context! {}).starts_with("ERROR")
        );
    }
}
