//! Spike for ADR 0006 / design-doc Q4 (MiniJinja 3.x):
//! A. Does a filter used as `{% filter __put("x") %}` reach a render-local extension,
//!    also when nested (inside if/for, inside another filter block, inside an included partial)?
//! B. Can the host read that extension after the render (to feed the layout)?
//! C. Does `|items` exist for map iteration?
//! D. Custom `empty` test and a `raw` filter aliasing safe output.
//! E. Does an extension survive a nested render started from a Rust function (env.get_template().render())?
use std::collections::BTreeMap;

use minijinja::value::Value;
use minijinja::{Environment, State};

#[derive(Default, Debug)]
struct RenderCtx {
    placeholders: BTreeMap<String, String>,
}

fn put(state: &mut State, body: String, name: String) -> String {
    let ctx = state.get_or_insert_extension(RenderCtx::default());
    ctx.placeholders.entry(name).or_default().push_str(&body);
    String::new()
}

fn nested_partial(state: &State, name: String) -> Result<Value, minijinja::Error> {
    // A nested render from a Rust function: does it see the outer extension?
    let tmpl = state.env().get_template(&name)?;
    let out = tmpl.render(minijinja::context! {})?;
    Ok(Value::from_safe_string(out))
}

fn main() {
    let mut env = Environment::new();
    // F. Twig-compatible output: booleans print "1"/"" and escaping covers only & < > " ' (htmlspecialchars).
    env.set_formatter(|out, state, value| {
        if value.kind() == minijinja::value::ValueKind::Bool { let b = value.is_true();
            return out.write_str(if b { "1" } else { "" }).map_err(Into::into);
        }
        if value.is_safe() || !matches!(state.auto_escape(), minijinja::AutoEscape::Html) {
            return minijinja::escape_formatter(out, state, value);
        }
        let s = value.to_string();
        let esc = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#039;");
        out.write_str(&esc).map_err(Into::into)
    });
    env.add_filter("__put", put);
    env.add_function("__nested", nested_partial);
    env.add_filter("raw", |v: Value| Value::from_safe_string(v.to_string()));
    env.add_test("empty", |v: Value| v.is_none() || v.is_undefined() || v.len() == Some(0) || v.to_string().is_empty());

    env.add_template("partials/sidebar.htm",
        "{% filter __put(\"scripts\") %}<script src=\"/side.js\"></script>{% endfilter %}<aside>{{ title }}</aside>").unwrap();
    env.add_template("partials/nested.htm",
        "{% filter __put(\"scripts\") %}<script src=\"/nested.js\"></script>{% endfilter %}N").unwrap();
    env.add_template("page.htm", r#"<h1>{{ title }}</h1>
{% filter __put("sidebar") %}<p>page sidebar</p>{% if true %}{% for i in [1,2] %}{% filter __put("scripts") %}<script>{{ i }}</script>{% endfilter %}{% endfor %}{% endif %}{% endfilter %}
{% with title="from partial" %}{% include "partials/sidebar.htm" %}{% endwith %}
{{ __nested("partials/nested.htm") }}
{% for k, v in m|items %}[{{ k }}={{ v }}]{% endfor %}
empty-list:{{ [] is empty }} empty-str:{{ "" is empty }} nonempty:{{ "x" is empty }} not-empty:{{ "x" is not empty }}
escaped:{{ html }} raw:{{ html|raw }}
bools:[{{ true }}][{{ false }}] slash:{{ "a/b" }} quote:{{ "it's" }}"#).unwrap();

    let tmpl = env.get_template("page.htm").unwrap();
    let ctx = minijinja::context! { title => "Hello", m => BTreeMap::from([("a", 1), ("b", 2)]), html => "<b>x</b>" };
    let captured = tmpl.render_captured(ctx).unwrap();
    println!("--- page output ---\n{}", captured.output());
    let rc = captured.state().get_extension::<RenderCtx>();
    println!("--- extension after render ---\n{rc:#?}");
}
