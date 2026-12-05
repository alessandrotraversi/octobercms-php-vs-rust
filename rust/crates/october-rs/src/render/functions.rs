//! The October functions and filters translated templates call (ADR 0006 mapping, ADR 0008).
//!
//! Safe (unescaped) output only from: `__page`, `__placeholder`, `__styles`, `__scripts`, `__meta`,
//! `__framework`, `__content` and `|raw` (mirrored in `docs/security/threat-model.md`). Component
//! markup is an included template, escaped like any other.

use std::collections::BTreeMap;
use std::sync::Arc;

use minijinja::value::{Value, ValueKind};
use minijinja::{Environment, Error, ErrorKind, State};

use super::content::{self, Format};
use super::{ComponentObject, MAX_PARTIAL_DEPTH, RenderState, Shared, with_htm};
use crate::template::twig::escape_html;
use crate::theme::{Kind, PathError, ThemeError};

fn fail(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidOperation, message.into())
}

fn render_state(state: &State) -> Result<Arc<RenderState>, Error> {
    state
        .lookup("__render")
        .and_then(|value| value.downcast_object::<RenderState>())
        .ok_or_else(|| fail("the October RS render state is missing"))
}

fn safe(text: String) -> Value {
    Value::from_safe_string(text)
}

/// A template map as `name → text`.
fn string_map(value: Option<&Value>) -> Result<BTreeMap<String, String>, Error> {
    let mut map = BTreeMap::new();
    if let Some(value) = value.filter(|v| v.kind() == ValueKind::Map) {
        for key in value.try_iter()? {
            let item = value.get_item(&key)?;
            let text = if item.is_none() || item.is_undefined() {
                String::new()
            } else {
                item.to_string()
            };
            map.insert(key.to_string(), text);
        }
    }
    Ok(map)
}

pub(super) fn register(env: &mut Environment<'static>, shared: &Arc<Shared>) {
    let s = Arc::clone(shared);
    env.add_function(
        "__partial_template",
        move |name: String, depth: i64| -> Result<String, Error> {
            if depth > MAX_PARTIAL_DEPTH {
                return Err(fail(format!(
                    "partial nesting deeper than {MAX_PARTIAL_DEPTH} (possible recursion)"
                )));
            }
            let file = with_htm(&name);
            match s.theme.get(Kind::Partial, &file) {
                Ok(_) => Ok(format!("partials/{file}")),
                Err(ThemeError::Path(
                    PathError::NotFound { .. }
                    | PathError::Escapes { .. }
                    | PathError::TooDeep { .. },
                )) => Err(fail(format!(
                    "partial \"{}\" not found in themes/{}/partials",
                    name.trim_end_matches(".htm"),
                    s.theme.name()
                ))),
                Err(error) => Err(fail(error.to_string())),
            }
        },
    );

    let s = Arc::clone(shared);
    env.add_function(
        "__content",
        move |name: String, vars: Option<Value>| -> Result<Value, Error> {
            let file = match s.theme.get(Kind::Content, &name) {
                Ok(file) => file,
                Err(ThemeError::Path(
                    PathError::NotFound { .. }
                    | PathError::Escapes { .. }
                    | PathError::TooDeep { .. },
                )) => {
                    return Err(fail(format!(
                        "content \"{name}\" not found in themes/{}/content",
                        s.theme.name()
                    )));
                }
                Err(error) => return Err(fail(error.to_string())),
            };
            let vars = string_map(vars.as_ref())?;
            Ok(safe(content::render(
                &file.sections.markup,
                Format::of(&file.relative_path),
                &vars,
            )))
        },
    );

    env.add_function("__page", |state: &State| -> Result<Value, Error> {
        let render = render_state(state)?;
        let body = render
            .page_body
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .unwrap_or_default();
        Ok(safe(body))
    });
    env.add_function(
        "__placeholder",
        |state: &State, name: String| -> Result<Value, Error> {
            Ok(safe(
                render_state(state)?.placeholder(&name).unwrap_or_default(),
            ))
        },
    );
    env.add_function(
        "__has_placeholder",
        |state: &State, name: String| -> Result<bool, Error> {
            Ok(render_state(state)?.placeholder(&name).is_some())
        },
    );
    env.add_filter(
        "__put",
        |state: &State,
         body: String,
         name: String,
         mode: Option<String>|
         -> Result<String, Error> {
            render_state(state)?.put(&name, &body, mode.as_deref());
            Ok(String::new())
        },
    );
    env.add_function(
        "__put_value",
        |state: &State, name: String, value: Value| -> Result<String, Error> {
            let text = if value.is_safe() {
                value.to_string()
            } else {
                escape_html(&value.to_string())
            };
            render_state(state)?.put(&name, &text, Some("replace"));
            Ok(String::new())
        },
    );
    // `{% styles %}` / `{% scripts %}` / `{% meta %}` print what was put into the placeholder of the
    // same name; F07 adds component assets in front.
    for (function, placeholder) in [
        ("__styles", "styles"),
        ("__scripts", "scripts"),
        ("__meta", "meta"),
    ] {
        env.add_function(function, move |state: &State| -> Result<Value, Error> {
            Ok(safe(
                render_state(state)?
                    .placeholder(placeholder)
                    .unwrap_or_default(),
            ))
        });
    }
    // `{% framework %}`: the vendored Larajax client; `extras` adds flash messages, loader and
    // validator (the bundle) and the extras stylesheet, as October v4 prints them (OBSERVED in
    // production, F13). Flash messages for full page loads need sessions (deferred).
    let s = Arc::clone(shared);
    env.add_function("__framework", move |extras: Option<String>| {
        let base = &s.settings.base_url;
        let script = |file: &str| {
            format!(
                "<script src=\"{base}{}\"></script>",
                crate::ajax::client_path(file)
            )
        };
        if extras.as_deref() == Some("extras") {
            safe(format!(
                "{}\n<link rel=\"stylesheet\" property=\"stylesheet\" href=\"{base}{}\">",
                script("framework-bundle.js"),
                crate::ajax::client_path("framework-extras.css")
            ))
        } else {
            safe(script("framework.js"))
        }
    });
    env.add_function("__flash", |_kind: Option<String>| {
        Value::from(Vec::<Value>::new())
    });
    env.add_function(
        "__component",
        |state: &State, alias: String, overrides: Option<Value>| -> Result<Value, Error> {
            let render = render_state(state)?;
            let component = render.components.get(&alias).ok_or_else(|| {
                fail(format!(
                    "component \"{alias}\" is not declared on this page or its layout"
                ))
            })?;
            let overrides = string_map(overrides.as_ref())?;
            if overrides.is_empty() {
                return Ok(Value::from_dyn_object(Arc::clone(component)));
            }
            // `{% component "posts" postsPerPage=5 %}` changes the properties this render sees.
            let mut object = ComponentObject::clone(component);
            object.properties.extend(overrides);
            Ok(Value::from_object(object))
        },
    );
    let s = Arc::clone(shared);
    env.add_function(
        "__component_template",
        move |state: &State, alias: String| -> Result<String, Error> {
            let render = render_state(state)?;
            let component = render.components.get(&alias).ok_or_else(|| {
                fail(format!(
                    "component \"{alias}\" is not declared on this page or its layout"
                ))
            })?;
            // The theme overrides the default markup with `partials/<alias>/default.htm`.
            let partial = format!("{alias}/default.htm");
            Ok(match s.theme.get(Kind::Partial, &partial) {
                Ok(_) => format!("partials/{partial}"),
                Err(_) => format!("components/{}/default.htm", component.name),
            })
        },
    );

    let s = Arc::clone(shared);
    env.add_filter(
        "page",
        move |state: &State,
              name: String,
              params: Option<Value>,
              persist: Option<bool>|
              -> Result<String, Error> {
            let (params, persist) = match &params {
                Some(value) if value.kind() == ValueKind::Bool => (None, value.is_true()),
                other => (other.clone(), persist.unwrap_or(true)),
            };
            let params = string_map(params.as_ref())?;
            let render = render_state(state)?;
            let current = persist.then_some(&render.params);
            let path = s
                .router
                .table()
                .url(&name, &params, current)
                .map_err(|error| fail(error.to_string()))?;
            Ok(absolute(&s.settings.base_url, &path))
        },
    );
    let s = Arc::clone(shared);
    env.add_filter("theme", move |path: String| {
        format!(
            "{}/themes/{}/{}",
            s.settings.base_url,
            s.theme.name(),
            path.trim_start_matches('/')
        )
    });
    // October `|md`: Markdown to HTML (theme text, trusted like content files).
    env.add_filter("md", |text: String| {
        safe(content::render(&text, Format::Markdown, &BTreeMap::new()))
    });
    // October `|md_safe`: Markdown with any raw HTML in the source escaped (F14).
    env.add_filter("md_safe", |text: String| {
        safe(content::markdown_safe(&text))
    });
    // October `|app`: a URL relative to the site root.
    let s = Arc::clone(shared);
    env.add_filter("app", move |path: String| {
        format!("{}/{}", s.settings.base_url, path.trim_start_matches('/'))
    });
    let s = Arc::clone(shared);
    env.add_filter("media", move |path: String| {
        format!(
            "{}/storage/app/media/{}",
            s.settings.base_url,
            path.trim_start_matches('/')
        )
    });
}

/// `base` + `path`; the home page is the bare origin, without a trailing slash, as October v4
/// prints it (OBSERVED, `tests/fixtures/rendering/home`).
pub(crate) fn absolute(base: &str, path: &str) -> String {
    if path == "/" && !base.is_empty() {
        base.to_owned()
    } else {
        format!("{base}{path}")
    }
}
