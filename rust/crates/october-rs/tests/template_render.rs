//! F03: translated templates compile and render with MiniJinja.
//!
//! The October functions here are stubs standing in for F05's runtime: just enough to show that each
//! translated tag is valid MiniJinja and wires its arguments, bodies and nesting as October does.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use minijinja::value::{Kwargs, Value};
use minijinja::{Environment, State, context};
use october_rs::template::{Status, translate, twig};

#[derive(Default)]
struct Placeholders(BTreeMap<String, String>);

fn put(state: &mut State, body: String, name: String, mode: Option<String>) -> String {
    let placeholders = &mut state.get_or_insert_extension(Placeholders::default()).0;
    let entry = placeholders.entry(name).or_default();
    match mode.as_deref() {
        Some("replace") => *entry = body,
        Some("once") if !entry.is_empty() => {}
        _ => entry.push_str(&body),
    }
    String::new()
}

fn put_value(state: &mut State, name: String, value: String) -> String {
    put(state, value, name, Some("replace".to_owned()))
}

fn placeholder(state: &State, name: String) -> Value {
    let text = state
        .get_extension::<Placeholders>()
        .and_then(|p| p.0.get(&name).cloned())
        .unwrap_or_default();
    Value::from_safe_string(text)
}

fn has_placeholder(state: &State, name: String) -> bool {
    state
        .get_extension::<Placeholders>()
        .is_some_and(|p| p.0.contains_key(&name))
}

fn environment(templates: &[(&str, &str)]) -> Environment<'static> {
    let mut env = Environment::new();
    twig::configure(&mut env);
    env.add_function("__partial_template", |name: String, _depth: i64| {
        format!("partials/{name}.htm")
    });
    env.add_function("__component_template", |alias: String| {
        format!("components/{alias}.htm")
    });
    env.add_function("__component", |alias: String, props: Value| {
        context! { alias, props }
    });
    env.add_function("__content", |name: String, vars: Option<Value>| {
        let name_var = vars
            .and_then(|v| v.get_attr("name").ok())
            .filter(|v| !v.is_undefined())
            .map_or_else(String::new, |v| v.to_string());
        Value::from_safe_string(format!("<div>content {name} {name_var}</div>"))
    });
    env.add_function("__page", || {
        Value::from_safe_string("<main>page</main>".to_owned())
    });
    env.add_function("__framework", |extras: Option<String>| {
        Value::from_safe_string(format!(
            "<script src=\"/framework{}.js\"></script>",
            extras.map_or(String::new(), |e| format!("-{e}"))
        ))
    });
    env.add_function("__styles", String::new);
    env.add_function("__scripts", |state: &State| {
        placeholder(state, "scripts".to_owned())
    });
    env.add_function("__meta", String::new);
    env.add_function("__flash", |kind: Option<String>, _kwargs: Kwargs| {
        let all = [("success", "Saved"), ("error", "Failed")];
        Value::from(
            all.iter()
                .filter(|(t, _)| kind.as_deref().is_none_or(|k| k == *t))
                .map(|(t, m)| context! { type => *t, message => *m })
                .collect::<Vec<_>>(),
        )
    });
    env.add_function("__placeholder", placeholder);
    env.add_function("__has_placeholder", has_placeholder);
    env.add_function("__put_value", put_value);
    env.add_filter("__put", put);
    for (name, source) in templates {
        let translated = translate(source, 1);
        let unsupported: Vec<_> = translated.unsupported().collect();
        assert!(unsupported.is_empty(), "{name}: {unsupported:?}");
        env.add_template_owned((*name).to_owned(), translated.source)
            .unwrap();
    }
    env
}

fn render(templates: &[(&str, &str)], ctx: Value) -> String {
    let env = environment(templates);
    env.get_template(templates[0].0)
        .unwrap()
        .render(ctx)
        .unwrap()
}

#[test]
fn partials_with_variables_bodies_and_puts() {
    let html = render(
        &[
            (
                "page.htm",
                "{% partial \"card\" title=post.title %}|{% partial 'card' body title='B' %}<i>{{ post.title }}</i>{% endpartial %}|{% placeholder scripts %}",
            ),
            (
                "partials/card.htm",
                "<h2>{{ title }}</h2>{{ body|raw }}{% put scripts once %}<script src=\"card.js\"></script>{% endput %}",
            ),
        ],
        context! { post => context! { title => "A & B" } },
    );
    assert_eq!(
        html,
        "<h2>A &amp; B</h2>|<h2>B</h2><i>A &amp; B</i>|<script src=\"card.js\"></script>"
    );
}

#[test]
fn placeholders_put_and_defaults() {
    let html = render(
        &[(
            "page.htm",
            "{% put sidebar %}<p>side</p>{% endput %}{% put sidebar %}<p>2</p>{% endput %}{% put activeNav = 'home' %}[{% placeholder sidebar %}][{% placeholder footer default %}<p>default</p>{% endplaceholder %}][{% placeholder sidebar default %}x{% endplaceholder %}][{% placeholder activeNav %}]",
        )],
        context! {},
    );
    assert_eq!(
        html,
        "[<p>side</p><p>2</p>][<p>default</p>][<p>side</p><p>2</p>][home]"
    );
}

#[test]
fn components_content_page_framework_flash() {
    let html = render(
        &[
            (
                "layout.htm",
                "{% framework extras %}{% page %}{% content \"about.htm\" name=\"John\" %}{% component 'posts' perPage=5 %}{% flash %}[{{ type }}:{{ message }}]{% endflash %}{% flash error %}<b>{{ message }}</b>{% endflash %}",
            ),
            (
                "components/posts.htm",
                "<ul data-alias=\"{{ __SELF__.alias }}\" data-n=\"{{ __SELF__.props.perPage }}\"></ul>",
            ),
        ],
        context! {},
    );
    assert_eq!(
        html,
        "<script src=\"/framework-extras.js\"></script><main>page</main><div>content about.htm John</div><ul data-alias=\"posts\" data-n=\"5\"></ul>[success:Saved][error:Failed]<b>Failed</b>"
    );
}

#[test]
fn twig_dialect_renders_as_in_twig() {
    let html = render(
        &[(
            "page.htm",
            "{% for k, v in {b: 1, a: 2} %}{{ k }}={{ v }};{% endfor %}|{% for i, v in list %}{{ i }}{{ v }}{% endfor %}|{% if list is empty %}E{% elseif list is not empty %}N{% endif %}|{{ none_value is null }}|{{ html|raw }}|{% verbatim %}{{ raw }}{% endverbatim %}",
        )],
        context! { list => vec!["x", "y"], html => "<b>b</b>", none_value => () },
    );
    assert_eq!(html, "b=1;a=2;|0x1y|N|1|<b>b</b>|{{ raw }}");
}

#[test]
fn errors_point_at_the_original_line() {
    let markup = "<h1>ok</h1>\n{% partial \"card\"\n   title=post.title %}\n{{ post.title + }}\n";
    let translated = translate(markup, 12);
    let mut env = Environment::new();
    twig::configure(&mut env);
    let error = env
        .add_template_owned("pages/home.htm", translated.source.clone())
        .expect_err("a broken expression is a compile error");
    assert_eq!(
        translated
            .describe_error("pages/home.htm", &error)
            .split(": ")
            .next(),
        Some("pages/home.htm:15")
    );
    // A runtime error inside a translated tag maps to the tag's first line.
    let mut env = environment(&[]);
    env.add_template_owned(
        "p.htm",
        translate("\n\n{% partial missing_name %}", 12).source,
    )
    .unwrap();
    let error = env
        .get_template("p.htm")
        .unwrap()
        .render(context! {})
        .unwrap_err();
    assert!(
        translate("\n\n{% partial missing_name %}", 12)
            .describe_error("pages/p.htm", &error)
            .starts_with("pages/p.htm:14: "),
        "{error:?}"
    );
}

#[test]
fn unsupported_constructs_keep_their_text() {
    let translated = translate(
        "<p>a</p>\n{% spaceless %}\n<b> x </b>\n{% endspaceless %}\n",
        3,
    );
    assert_eq!(
        translated.source,
        "<p>a</p>\n{% spaceless %}\n<b> x </b>\n{% endspaceless %}\n"
    );
    let first = &translated.diagnostics[0];
    assert_eq!(
        (first.line, first.column, first.status),
        (4, 1, Status::Unsupported)
    );
    assert_eq!(first.reason, "`{% spaceless %}` is not translated");
}

#[test]
fn conditional_null_coalescing_and_do() {
    let html = render(
        &[(
            "page",
            "{{ on ? 'yes' : 'no' }}|{{ off ? 'yes' }}|{{ name ?: 'anon' }}|\
             {{ post.title ?? 'Untitled' }}|{{ missing.deep.title ?? 'none here' }}|\
             {{ nothing ?? 'null' }}|{{ x ?? y ?? 'z' }}|\
             {% do range(2) %}done",
        )],
        context! { on => true, off => false, name => "", post => context! { title => "Hi" }, nothing => (), y => "why" },
    );
    assert_eq!(html, "yes||anon|Hi|none here|null|why|done");
}

#[test]
fn twig_ranges_include_their_end() {
    let html = render(
        &[(
            "page",
            "{% for n in 1..3 %}{{ n }}{% endfor %}|{{ (0..n)|length }}",
        )],
        context! { n => 4 },
    );
    assert_eq!(html, "123|5");
}
