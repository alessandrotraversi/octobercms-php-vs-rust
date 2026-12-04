//! Components (F07, ADR 0009): declared in a template's settings (`[blogPosts posts]`), properties
//! validated and resolved per request (`{{ :page }}`), run before rendering, and rendered with
//! `{% component "posts" %}` from the theme override or the embedded default markup.

mod blog_post;
mod blog_posts;
mod contact_form;
pub mod resources;
pub mod store;

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value as Json};

pub use store::{BoxFuture, MemoryStore, Message, MessageStore, Post, PostStore};

use crate::routing::{Table, pattern::Values};
use crate::theme::{Kind, TemplateFile, Theme, ini};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyKind {
    Integer {
        min: i64,
        max: i64,
    },
    Choice(&'static [&'static str]),
    Text,
    /// `key[] = …` lines, stored as a JSON array.
    List,
    /// `key[name] = …` lines, stored as a JSON object.
    Map,
    /// Like `Map`; each value is plain text or `{{ :param }}` (`resources` vars).
    Vars,
    /// Like `Map`; header names and values a theme may send (`resources` headers).
    Headers,
    /// Accepted by October, not by October RS; any value is an error with this reason.
    Unsupported(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct PropertySpec {
    pub name: &'static str,
    pub kind: PropertyKind,
    pub default: &'static str,
}

/// What a component run gives the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Variables exposed to the page and to the component's markup.
    Vars(Map<String, Json>),
    /// The requested record does not exist: the theme's 404 page answers.
    NotFound,
}

/// Everything a component sees while it runs.
pub struct RunContext<'a> {
    pub alias: &'a str,
    pub properties: &'a BTreeMap<String, String>,
    /// For each property set from a URL parameter, that parameter's name.
    pub sources: &'a BTreeMap<String, String>,
    pub params: &'a Values,
    pub table: &'a Table,
    /// The page being rendered (`blog`), for links back to it.
    pub page: &'a str,
    pub base_url: &'a str,
    pub store: &'a dyn PostStore,
}

pub trait Component: Send + Sync {
    fn name(&self) -> &'static str;
    fn properties(&self) -> &'static [PropertySpec];
    fn default_markup(&self) -> &'static str;
    /// AJAX handlers (F08).
    fn handlers(&self) -> &'static [&'static str] {
        &[]
    }
    fn run<'a>(&'a self, ctx: RunContext<'a>) -> BoxFuture<'a, Result<Outcome, String>>;
    /// Runs one of [`handlers`](Self::handlers). Called only with a listed name.
    fn handle<'a>(
        &'a self,
        handler: &'a str,
        ctx: HandlerContext<'a>,
    ) -> BoxFuture<'a, HandlerResult> {
        let _ = ctx;
        Box::pin(std::future::ready(HandlerResult::Failed {
            message: String::new(),
            detail: format!("{} has no handler {handler}", self.name()),
        }))
    }
}

/// What an AJAX handler sees.
pub struct HandlerContext<'a> {
    pub alias: &'a str,
    pub properties: &'a BTreeMap<String, String>,
    pub fields: &'a BTreeMap<String, String>,
    pub messages: &'a dyn MessageStore,
}

/// What an AJAX handler returns (F08).
#[derive(Debug, Clone, PartialEq)]
pub enum HandlerResult {
    /// Variables for the partials the request asked to update, and flash messages `(level, text)`.
    Done {
        vars: Map<String, Json>,
        flash: Vec<(String, String)>,
    },
    /// Field errors in order (Laravel's validation messages).
    Invalid(Vec<(String, Vec<String>)>),
    /// The handler could not finish: `message` is shown to the visitor, `detail` is logged.
    Failed { message: String, detail: String },
}

/// The components October RS knows (compiled in, ADR 0009).
pub struct Registry {
    components: Vec<Box<dyn Component>>,
}

impl Registry {
    pub fn builtin() -> Registry {
        Registry {
            components: vec![
                Box::new(blog_posts::BlogPosts),
                Box::new(blog_post::BlogPost),
                Box::new(contact_form::ContactForm),
                Box::new(resources::Resources),
            ],
        }
    }

    pub fn get(&self, name: &str) -> Option<&dyn Component> {
        self.components
            .iter()
            .find(|c| c.name() == name)
            .map(AsRef::as_ref)
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.components.iter().map(|c| c.name())
    }
}

/// A component declaration problem, located in the theme file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentError {
    pub file: String,
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ComponentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

/// One `[name alias]` section, with property lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub file: String,
    pub line: usize,
    pub name: String,
    pub alias: String,
    /// `(key, raw value, line)`
    pub properties: Vec<(String, String, usize)>,
}

pub fn declarations(file: &TemplateFile) -> Vec<Declaration> {
    file.sections
        .settings
        .sections
        .iter()
        .map(|section| Declaration {
            file: file.relative_path.clone(),
            line: section.line,
            name: section.name.clone(),
            alias: section.handle().to_owned(),
            properties: section
                .entries
                .iter()
                .map(|entry| {
                    let raw = match &entry.value {
                        ini::Value::Scalar(scalar) => scalar.value.clone(),
                        // `key[] = …` → JSON array; `key[name] = …` → JSON object.
                        ini::Value::List(items) if items.iter().any(|(name, _)| name.is_some()) => {
                            serde_json::Value::Object(
                                items
                                    .iter()
                                    .map(|(name, s)| {
                                        (
                                            name.clone().unwrap_or_default(),
                                            serde_json::Value::String(s.value.clone()),
                                        )
                                    })
                                    .collect(),
                            )
                            .to_string()
                        }
                        ini::Value::List(items) => serde_json::Value::Array(
                            items
                                .iter()
                                .map(|(_, s)| serde_json::Value::String(s.value.clone()))
                                .collect(),
                        )
                        .to_string(),
                    };
                    (entry.key.clone(), raw, entry.line)
                })
                .collect(),
        })
        .collect()
}

/// `{{ :page }}` → `page`.
pub fn parameter_reference(raw: &str) -> Option<&str> {
    let inner = raw.trim().strip_prefix("{{")?.strip_suffix("}}")?.trim();
    let name = inner.strip_prefix(':')?;
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')).then_some(name)
}

/// A declaration bound to its component, with properties resolved for one request.
pub struct Instance<'r> {
    pub declaration: Declaration,
    pub component: &'r dyn Component,
    pub properties: BTreeMap<String, String>,
    pub sources: BTreeMap<String, String>,
}

fn check_value(spec: &PropertySpec, value: &str) -> Result<(), String> {
    match spec.kind {
        PropertyKind::Integer { min, max } => match value.trim().parse::<i64>() {
            Ok(n) if (min..=max).contains(&n) => Ok(()),
            _ => Err(format!(
                "{} must be an integer from {min} to {max}, found `{value}`",
                spec.name
            )),
        },
        PropertyKind::Choice(allowed) if !allowed.contains(&value) => Err(format!(
            "{} must be one of {}, found `{value}`",
            spec.name,
            allowed
                .iter()
                .map(|a| format!("`{a}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
        PropertyKind::Unsupported(reason) if !value.trim().is_empty() => Err(reason.to_owned()),
        PropertyKind::Headers => {
            let entries: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(value).unwrap_or_default();
            entries
                .iter()
                .find_map(|(name, v)| resources::header_problem(name, v.as_str().unwrap_or("")))
                .map_or(Ok(()), Err)
        }
        PropertyKind::Vars => {
            let entries: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(value).unwrap_or_default();
            match entries
                .iter()
                .find(|(_, v)| !v.as_str().is_some_and(resources::var_is_supported))
            {
                Some((name, _)) => Err(format!(
                    "vars[{name}]: only plain values and `{{{{ :param }}}}` are supported"
                )),
                None => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

/// Binds a declaration and resolves its properties. Values written in the file must be valid (an
/// error names the file, line and allowed values); values taken from URL parameters fall back to
/// the property's default when they are missing or invalid.
pub fn instantiate<'r>(
    registry: &'r Registry,
    declaration: &Declaration,
    params: &Values,
) -> Result<Instance<'r>, ComponentError> {
    let component = registry
        .get(&declaration.name)
        .ok_or_else(|| ComponentError {
            file: declaration.file.clone(),
            line: declaration.line,
            message: format!(
                "unknown component `{}` (available: {})",
                declaration.name,
                registry.names().collect::<Vec<_>>().join(", ")
            ),
        })?;
    let mut properties = BTreeMap::new();
    let mut sources = BTreeMap::new();
    for spec in component.properties() {
        let written = declaration
            .properties
            .iter()
            .find(|(key, _, _)| key == spec.name);
        let value = match written {
            Some((_, raw, line)) => match parameter_reference(raw) {
                Some(param) => {
                    sources.insert(spec.name.to_owned(), param.to_owned());
                    let from_url = params
                        .iter()
                        .find(|(name, _)| name == param)
                        .and_then(|(_, value)| value.clone());
                    match from_url {
                        Some(value) if check_value(spec, &value).is_ok() => value,
                        _ => spec.default.to_owned(),
                    }
                }
                None => {
                    check_value(spec, raw).map_err(|message| ComponentError {
                        file: declaration.file.clone(),
                        line: *line,
                        message,
                    })?;
                    raw.clone()
                }
            },
            None => spec.default.to_owned(),
        };
        properties.insert(spec.name.to_owned(), value);
    }
    Ok(Instance {
        declaration: declaration.clone(),
        component,
        properties,
        sources,
    })
}

/// Declaration problems in every page and layout: unknown components and invalid written values.
pub fn check(theme: &Theme, registry: &Registry) -> Vec<ComponentError> {
    let mut problems = Vec::new();
    for kind in [Kind::Layout, Kind::Page] {
        let Ok(names) = theme.list(kind) else {
            continue;
        };
        for name in names {
            let Ok(file) = theme.get(kind, &name) else {
                continue;
            };
            for declaration in declarations(&file) {
                if let Err(error) = instantiate(registry, &declaration, &Vec::new()) {
                    problems.push(error);
                }
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration(name: &str, props: &[(&str, &str)]) -> Declaration {
        Declaration {
            file: "pages/blog.htm".to_owned(),
            line: 4,
            name: name.to_owned(),
            alias: name.to_owned(),
            properties: props
                .iter()
                .enumerate()
                .map(|(i, (k, v))| ((*k).to_owned(), (*v).to_owned(), 5 + i))
                .collect(),
        }
    }

    #[test]
    fn parameter_references() {
        assert_eq!(parameter_reference("{{ :page }}"), Some("page"));
        assert_eq!(parameter_reference("{{:slug}}"), Some("slug"));
        assert_eq!(parameter_reference("{{ page }}"), None);
        assert_eq!(parameter_reference("10"), None);
    }

    #[test]
    fn properties_resolve_and_validate() {
        let registry = Registry::builtin();
        let params = vec![("page".to_owned(), Some("3".to_owned()))];
        let decl = declaration(
            "blogPosts",
            &[("postsPerPage", "5"), ("pageNumber", "{{ :page }}")],
        );
        let instance = instantiate(&registry, &decl, &params).unwrap();
        assert_eq!(instance.properties["postsPerPage"], "5");
        assert_eq!(instance.properties["pageNumber"], "3");
        assert_eq!(instance.properties["sortOrder"], "published_at desc");
        assert_eq!(instance.sources["pageNumber"], "page");
        // Invalid or missing URL values fall back to the default.
        let bad = vec![("page".to_owned(), Some("x".to_owned()))];
        assert_eq!(
            instantiate(&registry, &decl, &bad).unwrap().properties["pageNumber"],
            "1"
        );
        assert_eq!(
            instantiate(&registry, &decl, &Vec::new())
                .unwrap()
                .properties["pageNumber"],
            "1"
        );
    }

    #[test]
    fn written_values_out_of_range_fail_with_file_line_and_range() {
        let registry = Registry::builtin();
        for value in ["0", "51", "ten"] {
            let decl = declaration("blogPosts", &[("postsPerPage", value)]);
            let error = instantiate(&registry, &decl, &Vec::new()).err().unwrap();
            assert_eq!(
                error.to_string(),
                format!(
                    "pages/blog.htm:5: postsPerPage must be an integer from 1 to 50, found `{value}`"
                )
            );
        }
        let decl = declaration("blogPosts", &[("sortOrder", "title")]);
        assert_eq!(
            instantiate(&registry, &decl, &Vec::new())
                .err()
                .unwrap()
                .message,
            "sortOrder must be one of `published_at desc`, `published_at asc`, found `title`"
        );
        let error = instantiate(&registry, &declaration("blogArchive", &[]), &Vec::new())
            .err()
            .unwrap();
        assert_eq!(
            error.to_string(),
            "pages/blog.htm:4: unknown component `blogArchive` (available: blogPosts, blogPost, contactForm, resources)"
        );
    }
}
