//! `resources`: October's CMS component that injects assets, variables and headers into a page
//! (F14). Source: https://docs.octobercms.com/4.x/cms/components/resources.html
//!
//! ```ini
//! [resources]
//! css[] = "blocks/carousel.css"     ; assets/css/blocks/carousel.css
//! js[] = "app.js"                   ; assets/js/app.js
//! module[] = "app.js"               ; assets/js/app.js, type="module"
//! vars[activeNav] = "blog"          ; a page variable
//! vars[slug] = "{{ :slug }}"        ; from the URL parameter
//! headers[Content-Type] = "text/xml"
//! ```
//!
//! October bundles `css` and `js` into one combined file each; October RS links every file on its
//! own (documented divergence). `less` and `scss` need a compiler and are not supported.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json};

use super::{
    BoxFuture, Component, Outcome, PropertyKind, PropertySpec, RunContext, parameter_reference,
};

/// Reserved variable keys the renderer reads (never exposed as page variables).
pub const STYLES: &str = "__resources_styles";
pub const SCRIPTS: &str = "__resources_scripts";
pub const HEADERS: &str = "__resources_headers";

/// Headers a theme may not set: they belong to the server and the session.
const FORBIDDEN_HEADERS: [&str; 6] = [
    "set-cookie",
    "content-length",
    "transfer-encoding",
    "connection",
    "host",
    "x-request-id",
];

pub struct Resources;

const PROPERTIES: &[PropertySpec] = &[
    PropertySpec {
        name: "css",
        kind: PropertyKind::List,
        default: "",
    },
    PropertySpec {
        name: "js",
        kind: PropertyKind::List,
        default: "",
    },
    PropertySpec {
        name: "module",
        kind: PropertyKind::List,
        default: "",
    },
    PropertySpec {
        name: "less",
        kind: PropertyKind::Unsupported(
            "`less` needs a LESS compiler, which October RS does not have; compile to CSS and use `css[]`",
        ),
        default: "",
    },
    PropertySpec {
        name: "scss",
        kind: PropertyKind::Unsupported(
            "`scss` needs a SCSS compiler, which October RS does not have; compile to CSS and use `css[]`",
        ),
        default: "",
    },
    PropertySpec {
        name: "vars",
        kind: PropertyKind::Vars,
        default: "",
    },
    PropertySpec {
        name: "headers",
        kind: PropertyKind::Headers,
        default: "",
    },
];

/// A list property: the JSON array the declaration stored, or one plain value.
fn list(raw: &str) -> Vec<String> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_else(|_| vec![raw.to_owned()])
}

/// A map property: the JSON object the declaration stored.
fn map(raw: &str) -> Vec<(String, String)> {
    serde_json::from_str::<Map<String, Json>>(raw)
        .map(|m| {
            m.into_iter()
                .map(|(k, v)| (k, v.as_str().map_or_else(|| v.to_string(), str::to_owned)))
                .collect()
        })
        .unwrap_or_default()
}

/// A relative asset path under `assets/<folder>/`; `..` and absolute paths are refused.
fn asset(folder: &str, file: &str) -> Result<String, String> {
    let file = file.trim().trim_start_matches('/');
    if file.is_empty() || file.split('/').any(|part| part == ".." || part.is_empty()) {
        return Err(format!("invalid asset path `{file}`"));
    }
    Ok(format!("assets/{folder}/{file}"))
}

/// Why a theme may not send this header, if it may not.
pub fn header_problem(name: &str, value: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let valid_name = !lower.is_empty()
        && lower
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if !valid_name || FORBIDDEN_HEADERS.contains(&lower.as_str()) {
        return Some(format!("headers[{name}] cannot be set by a theme"));
    }
    if value.chars().any(|c| c == '\r' || c == '\n') {
        return Some(format!("headers[{name}] contains a line break"));
    }
    None
}

/// Checks a `vars` value: plain text, or `{{ :param }}`. Other Twig inside vars is not evaluated.
pub fn var_is_supported(value: &str) -> bool {
    !value.contains("{{") || parameter_reference(value).is_some()
}

impl Component for Resources {
    fn name(&self) -> &'static str {
        "resources"
    }

    fn properties(&self) -> &'static [PropertySpec] {
        PROPERTIES
    }

    fn default_markup(&self) -> &'static str {
        ""
    }

    fn run<'a>(&'a self, ctx: RunContext<'a>) -> BoxFuture<'a, Result<Outcome, String>> {
        Box::pin(async move {
            let get = |name: &str| ctx.properties.get(name).map_or("", String::as_str);
            let mut vars = Map::new();
            for (name, value) in map(get("vars")) {
                let value = match parameter_reference(&value) {
                    Some(param) => ctx
                        .params
                        .iter()
                        .find(|(k, _)| k == param)
                        .and_then(|(_, v)| v.clone())
                        .unwrap_or_default(),
                    None if value.contains("{{") => {
                        return Err(format!(
                            "vars[{name}]: only plain values and `{{{{ :param }}}}` are supported"
                        ));
                    }
                    None => value,
                };
                vars.insert(name, Json::String(value));
            }
            let mut styles = Vec::new();
            for file in list(get("css")) {
                styles.push(Json::String(asset("css", &file)?));
            }
            let mut scripts = Vec::new();
            for file in list(get("js")) {
                scripts.push(serde_json::json!({ "src": asset("js", &file)?, "module": false }));
            }
            for file in list(get("module")) {
                scripts.push(serde_json::json!({ "src": asset("js", &file)?, "module": true }));
            }
            let mut headers = Map::new();
            for (name, value) in map(get("headers")) {
                if let Some(problem) = header_problem(&name, &value) {
                    return Err(problem);
                }
                headers.insert(name, Json::String(value));
            }
            vars.insert(STYLES.to_owned(), Json::Array(styles));
            vars.insert(SCRIPTS.to_owned(), Json::Array(scripts));
            vars.insert(HEADERS.to_owned(), Json::Object(headers));
            Ok(Outcome::Vars(vars))
        })
    }
}

/// Headers the page's `resources` components asked for, in declaration order.
pub fn headers_of(vars: &Map<String, Json>) -> BTreeMap<String, String> {
    vars.get(HEADERS)
        .and_then(Json::as_object)
        .map(|h| {
            h.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_maps_and_paths() {
        assert_eq!(list(r#"["a.css","b/c.css"]"#), vec!["a.css", "b/c.css"]);
        assert_eq!(list("one.js"), vec!["one.js"]);
        assert!(list("").is_empty());
        assert_eq!(
            map(r#"{"activeNav":"blog","n":"1"}"#),
            vec![
                ("activeNav".to_owned(), "blog".to_owned()),
                ("n".to_owned(), "1".to_owned())
            ]
        );
        assert_eq!(
            asset("css", "blocks/x.css").unwrap(),
            "assets/css/blocks/x.css"
        );
        assert!(asset("css", "../secret").is_err());
        assert!(asset("js", "a//b.js").is_err());
        assert!(var_is_supported("blog"));
        assert!(var_is_supported("{{ :slug }}"));
        assert!(!var_is_supported("Author {{ author.id }}"));
    }
}
