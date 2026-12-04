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
    // Twig's meaning where MiniJinja's built-in differs.
    env.add_filter("replace", replace);
    env.add_filter("slice", slice);
    // Twig filters MiniJinja does not have.
    env.add_filter("keys", keys);
    env.add_filter("merge", merge);
    env.add_filter("nl2br", nl2br);
    env.add_filter("striptags", striptags);
    env.add_filter("url_encode", url_encode);
    env.add_filter("json_encode", json_encode);
    env.add_filter("number_format", number_format);
}

fn invalid(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidOperation, message.into())
}

/// Twig `replace`: a map of `search → replacement` applied like PHP `strtr` (longest key first,
/// no re-replacing); also accepts MiniJinja's `replace(from, to)`.
fn replace(value: String, from: Value, to: Option<String>) -> Result<String, Error> {
    if from.kind() != ValueKind::Map {
        return Ok(value.replace(&from.to_string(), &to.unwrap_or_default()));
    }
    let mut pairs: Vec<(String, String)> = Vec::new();
    for key in from.try_iter()? {
        pairs.push((key.to_string(), from.get_item(&key)?.to_string()));
    }
    pairs.retain(|(k, _)| !k.is_empty());
    pairs.sort_by_key(|(key, _)| std::cmp::Reverse(key.len()));
    let mut out = String::with_capacity(value.len());
    let mut rest = value.as_str();
    'outer: while !rest.is_empty() {
        for (key, replacement) in &pairs {
            if let Some(after) = rest.strip_prefix(key.as_str()) {
                out.push_str(replacement);
                rest = after;
                continue 'outer;
            }
        }
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            out.push(c);
        }
        rest = chars.as_str();
    }
    Ok(out)
}

/// PHP-style `(start, length)` on a count: negative start counts from the end, negative length
/// stops that many before the end.
fn bounds(count: usize, start: i64, length: Option<i64>) -> (usize, usize) {
    let count = i64::try_from(count).unwrap_or(i64::MAX);
    let from = if start < 0 {
        (count + start).max(0)
    } else {
        start.min(count)
    };
    let to = match length {
        None => count,
        Some(n) if n < 0 => (count + n).max(from),
        Some(n) => (from + n).min(count),
    };
    (
        usize::try_from(from).unwrap_or(0),
        usize::try_from(to).unwrap_or(0),
    )
}

/// Twig `slice(start, length)` on strings (by character) and lists.
fn slice(value: Value, start: i64, length: Option<i64>) -> Result<Value, Error> {
    if let Some(text) = value.as_str() {
        let chars: Vec<char> = text.chars().collect();
        let (from, to) = bounds(chars.len(), start, length);
        return Ok(Value::from(chars[from..to].iter().collect::<String>()));
    }
    let items: Vec<Value> = value.try_iter()?.collect();
    let (from, to) = bounds(items.len(), start, length);
    Ok(Value::from(items[from..to].to_vec()))
}

fn keys(value: Value) -> Result<Value, Error> {
    match value.kind() {
        ValueKind::Map => Ok(Value::from(value.try_iter()?.collect::<Vec<_>>())),
        ValueKind::Seq | ValueKind::Iterable => Ok(Value::from(
            (0..value.try_iter()?.count())
                .map(Value::from)
                .collect::<Vec<_>>(),
        )),
        ValueKind::Undefined | ValueKind::None => Ok(Value::from(Vec::<Value>::new())),
        kind => Err(invalid(format!(
            "the keys filter expects a map or a list, found {kind}"
        ))),
    }
}

/// Twig `merge`: lists are appended; maps are combined, the argument winning.
fn merge(value: Value, other: Value) -> Result<Value, Error> {
    if value.kind() == ValueKind::Map || other.kind() == ValueKind::Map {
        let mut pairs: Vec<(Value, Value)> = Vec::new();
        for source in [&value, &other] {
            if source.kind() != ValueKind::Map {
                continue;
            }
            for key in source.try_iter()? {
                let item = source.get_item(&key)?;
                pairs.retain(|(k, _)| k != &key);
                pairs.push((key, item));
            }
        }
        return Ok(Value::from_pairs(pairs));
    }
    let mut items: Vec<Value> = value.try_iter()?.collect();
    items.extend(other.try_iter()?);
    Ok(Value::from(items))
}

/// Twig `nl2br`: escapes the text (unless already safe) and adds `<br />` before each newline.
fn nl2br(value: Value) -> Value {
    let text = if value.is_safe() {
        value.to_string()
    } else {
        escape_html(&value.to_string())
    };
    Value::from_safe_string(
        text.replace("\r\n", "<br />\r\n")
            .replace('\n', "<br />\n")
            .replace("\r<br />", "\r"),
    )
}

/// Twig `striptags`: removes `<…>` tags.
fn striptags(value: String) -> String {
    let mut out = String::with_capacity(value.len());
    let mut in_tag = false;
    for c in value.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

fn raw_url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Twig `url_encode`: RFC 3986 for a string; a query string for a map.
fn url_encode(value: Value) -> Result<String, Error> {
    if value.kind() != ValueKind::Map {
        return Ok(raw_url_encode(&value.to_string()));
    }
    let mut parts = Vec::new();
    for key in value.try_iter()? {
        let item = value.get_item(&key)?;
        parts.push(format!(
            "{}={}",
            raw_url_encode(&key.to_string()),
            raw_url_encode(&item.to_string())
        ));
    }
    Ok(parts.join("&"))
}

/// Twig `json_encode` with PHP's default flags: `/` as `\/`, non-ASCII as `\uXXXX`.
fn json_encode(value: Value) -> Result<String, Error> {
    let json = serde_json::to_string(&value).map_err(|e| invalid(e.to_string()))?;
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        match c {
            '/' => out.push_str("\\/"),
            c if !c.is_ascii() => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    Ok(out)
}

/// Twig `number_format(decimals = 0, point = '.', thousands = ',')`, rounding half away from zero.
fn number_format(
    value: f64,
    decimals: Option<i64>,
    point: Option<String>,
    thousands: Option<String>,
) -> String {
    let decimals = usize::try_from(decimals.unwrap_or(0).clamp(0, 20)).unwrap_or(0);
    let point = point.unwrap_or_else(|| ".".to_owned());
    let thousands = thousands.unwrap_or_else(|| ",".to_owned());
    let factor = 10f64.powi(i32::try_from(decimals).unwrap_or(0));
    let rounded = (value.abs() * factor).round() / factor;
    let text = format!("{rounded:.decimals$}");
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let mut grouped = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push_str(&thousands);
        }
        grouped.push(digit);
    }
    let sign = if value < 0.0 && rounded != 0.0 {
        "-"
    } else {
        ""
    };
    if fraction.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}{point}{fraction}")
    }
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
    fn twig_filters() {
        let ctx = context! { text => "a<b>\nc", list => vec![1, 2, 3, 4], map => context! { a => 1, b => 2 } };
        assert_eq!(
            render(
                "{{ 'I like this and that.'|replace({'this': 'cats', 'that': 'dogs'}) }}",
                ctx.clone()
            ),
            "I like cats and dogs."
        );
        assert_eq!(
            render(
                "{{ 'abab'|replace({'a': 'b', 'b': 'a'}) }}|{{ 'x-y'|replace('-', '+') }}",
                ctx.clone()
            ),
            "baba|x+y"
        );
        assert_eq!(
            render(
                "{{ 'October'|slice(1, 3) }}|{{ list|slice(1, 2)|join(',') }}|{{ list|slice(-2)|join(',') }}|{{ 'abc'|slice(0, -1) }}",
                ctx.clone()
            ),
            "cto|2,3|3,4|ab"
        );
        assert_eq!(
            render(
                "{{ map|keys|join(',') }}|{{ list|merge([5])|join(',') }}|{{ map|merge({'b': 9, 'c': 3})|json_encode }}",
                ctx.clone()
            ),
            "a,b|1,2,3,4,5|{&quot;a&quot;:1,&quot;b&quot;:9,&quot;c&quot;:3}"
        );
        assert_eq!(
            render(
                "{{ text|nl2br }}|{{ '<p>Hi <b>there</b></p>'|striptags }}",
                ctx.clone()
            ),
            "a&lt;b&gt;<br />\nc|Hi there"
        );
        assert_eq!(
            render(
                "{{ 'a b/é'|url_encode }}|{{ {'q': 'a b', 'n': 1}|url_encode }}",
                ctx.clone()
            ),
            "a%20b%2F%C3%A9|q=a%20b&amp;n=1"
        );
        assert_eq!(
            render("{{ {'u': 'a/b é'}|json_encode|raw }}", ctx.clone()),
            "{\"u\":\"a\\/b \\u00e9\"}"
        );
        assert_eq!(
            render(
                "{{ 1234567.891|number_format }}|{{ 1234567.891|number_format(2) }}|{{ 1234.5|number_format(2, ',', '.') }}|{{ -0.5|number_format }}|{{ 2.5|number_format }}",
                ctx
            ),
            "1,234,568|1,234,567.89|1.234,50|-1|3"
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
