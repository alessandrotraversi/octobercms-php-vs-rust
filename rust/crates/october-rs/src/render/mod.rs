//! The render pipeline (F05, ADR 0008): page first, then its layout, with one render state per
//! request; partials and content through the same MiniJinja environment.

mod ajax;
pub use ajax::GENERIC_ERROR;
pub mod content;
mod functions;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use minijinja::value::{Object, Serde, Value};
use minijinja::{Environment, Error, ErrorKind, syntax::SyntaxConfig};

use crate::component::{self, Instance, Outcome, PostStore, Registry, RunContext};
use crate::routing::{Match, Router, Table, pattern::Values};
use crate::template::{self, twig};
use crate::theme::{Kind, PathError, TemplateFile, Theme, ThemeError, ini};

/// Partials nested deeper than this stop the render (PRD F05).
pub const MAX_PARTIAL_DEPTH: i64 = 32;

/// What `APP_URL`, `APP_DEBUG` and `APP_ENV` say.
#[derive(Debug, Clone)]
pub struct Settings {
    /// `APP_URL` without a trailing slash; prefixed to `|page`, `|theme` and `|media` URLs.
    pub base_url: String,
    pub debug: bool,
    pub environment: String,
}

impl Settings {
    pub fn from_env() -> Settings {
        let get = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
        Settings {
            base_url: get("APP_URL")
                .unwrap_or_default()
                .trim_end_matches('/')
                .to_owned(),
            debug: get("APP_DEBUG").is_some_and(|v| {
                matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "on")
            }),
            environment: get("APP_ENV").unwrap_or_else(|| "production".to_owned()),
        }
    }
}

/// Per-render state reachable from template functions as the `__render` context value.
#[derive(Debug, Default)]
pub struct RenderState {
    pub params: Values,
    pub(crate) components: BTreeMap<String, Arc<ComponentObject>>,
    placeholders: Mutex<BTreeMap<String, String>>,
    once: Mutex<HashSet<String>>,
    page_body: Mutex<Option<String>>,
}

impl Object for RenderState {}

impl RenderState {
    fn put(&self, name: &str, body: &str, mode: Option<&str>) {
        let mut placeholders = self
            .placeholders
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match mode {
            Some("replace") => {
                placeholders.insert(name.to_owned(), body.to_owned());
            }
            // The same asset tag is added once (`resources`, F14).
            Some("once-each") => {
                let entry = placeholders.entry(name.to_owned()).or_default();
                if !entry.contains(body) {
                    entry.push_str(body);
                }
            }
            Some("once") => {
                let first = self
                    .once
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(name.to_owned());
                if first {
                    placeholders
                        .entry(name.to_owned())
                        .or_default()
                        .push_str(body);
                }
            }
            _ => placeholders
                .entry(name.to_owned())
                .or_default()
                .push_str(body),
        }
    }

    fn placeholder(&self, name: &str) -> Option<String> {
        self.placeholders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(name)
            .cloned()
    }
}

/// A render failure, located in the original theme file when possible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderError {
    pub message: String,
    pub file: Option<String>,
    pub line: Option<usize>,
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// What the HTTP layer sends back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    /// `text/html` when true, `text/plain` otherwise.
    pub html: bool,
    pub body: String,
    pub request_id: Option<String>,
    /// Extra response headers (`resources` component, F14).
    pub headers: Vec<(String, String)>,
}

pub(crate) struct Shared {
    pub theme: Arc<Theme>,
    pub router: Arc<Router>,
    pub settings: Settings,
    pub registry: Arc<Registry>,
    warned: Mutex<HashSet<String>>,
}

struct Generation {
    env: Environment<'static>,
    loaded: Arc<Mutex<HashMap<String, Arc<TemplateFile>>>>,
}

pub struct Engine {
    shared: Arc<Shared>,
    current: Mutex<(Arc<Generation>, Instant)>,
    recheck: Duration,
}

impl Engine {
    pub fn new(router: Arc<Router>, settings: Settings, registry: Arc<Registry>) -> Engine {
        Engine::with_recheck(router, settings, registry, Duration::from_millis(250))
    }

    pub fn with_recheck(
        router: Arc<Router>,
        settings: Settings,
        registry: Arc<Registry>,
        recheck: Duration,
    ) -> Engine {
        let shared = Arc::new(Shared {
            theme: Arc::clone(router.theme()),
            router,
            settings,
            registry,
            warned: Mutex::new(HashSet::new()),
        });
        let generation = Arc::new(Generation::new(&shared));
        Engine {
            shared,
            current: Mutex::new((generation, Instant::now())),
            recheck,
        }
    }

    pub fn router(&self) -> &Arc<Router> {
        &self.shared.router
    }

    pub fn theme(&self) -> &Arc<Theme> {
        &self.shared.theme
    }

    pub fn settings(&self) -> &Settings {
        &self.shared.settings
    }

    pub fn registry(&self) -> &Arc<Registry> {
        &self.shared.registry
    }

    /// The environment, replaced when a template it loaded changed on disk.
    fn generation(&self) -> Arc<Generation> {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        if current.1.elapsed() >= self.recheck {
            current.1 = Instant::now();
            if current.0.is_stale(&self.shared.theme) {
                current.0 = Arc::new(Generation::new(&self.shared));
            }
        }
        Arc::clone(&current.0)
    }

    /// Answers a request path (ADR 0008): match the route, prepare the page, its layout and their
    /// components, run the components, render page then layout. A component that finds nothing
    /// (an unknown slug) hands over to the theme's 404 page.
    pub async fn reply(&self, path: &str, store: &dyn PostStore) -> Reply {
        let (table, found) = self.shared.router.find(path);
        let (found, status) = match found {
            Some(found) => (found, 200),
            None => match not_found_match(&table) {
                Some(found) => (found, 404),
                None if path == "/" && table.routes.is_empty() => {
                    return plain(200, PLACEHOLDER_BODY);
                }
                None => return plain(404, NOT_FOUND_BODY),
            },
        };
        match self.page_reply(&table, found, status, store).await {
            Ok(Some(reply)) => reply,
            // A component reported "not found" on a regular page.
            Ok(None) if status == 200 => match not_found_match(&table) {
                Some(found) => match self.page_reply(&table, found, 404, store).await {
                    Ok(Some(reply)) => reply,
                    Ok(None) => plain(404, NOT_FOUND_BODY),
                    Err(error) => self.error_reply(&error),
                },
                None => plain(404, NOT_FOUND_BODY),
            },
            Ok(None) => plain(404, NOT_FOUND_BODY),
            Err(error) => self.error_reply(&error),
        }
    }

    /// `Ok(None)` when a component reported that its record does not exist.
    async fn page_reply(
        &self,
        table: &Table,
        found: Match,
        status: u16,
        store: &dyn PostStore,
    ) -> Result<Option<Reply>, RenderError> {
        let prepared = self.prepare(found)?;
        let Some(outcomes) = self.run(&prepared, table, store).await? else {
            return Ok(None);
        };
        let headers = outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                Outcome::Vars(vars) => Some(crate::component::resources::headers_of(vars)),
                Outcome::NotFound => None,
            })
            .flatten()
            .collect();
        let body = self.render(&prepared, outcomes)?;
        Ok(Some(Reply {
            status,
            html: true,
            body,
            request_id: None,
            headers,
        }))
    }

    /// Loads the page and its layout, and binds their component declarations (page wins on an
    /// alias used by both). Property errors name the file and line.
    pub fn prepare(&self, found: Match) -> Result<Prepared<'_>, RenderError> {
        let page = self
            .shared
            .theme
            .get(Kind::Page, &format!("{}.htm", found.page))
            .map_err(|error| located(error.to_string(), &found.file, None))?;
        let layout = match page
            .sections
            .settings
            .get("layout")
            .and_then(|e| e.value.as_str().map(|v| (v, e.line)))
        {
            Some(("", _)) => None,
            Some((name, line)) => match self.shared.theme.get(Kind::Layout, &with_htm(name)) {
                Ok(file) => Some(file),
                Err(ThemeError::Path(PathError::NotFound { .. })) => {
                    return Err(located(
                        format!(
                            "layout \"{name}\" not found (from {}:{line})",
                            page.relative_path
                        ),
                        &page.relative_path,
                        Some(line),
                    ));
                }
                Err(error) => {
                    return Err(located(error.to_string(), &page.relative_path, Some(line)));
                }
            },
            None => None,
        };
        let mut instances: Vec<Instance<'_>> = Vec::new();
        let files = layout.iter().chain(std::iter::once(&page));
        for file in files {
            for declaration in component::declarations(file) {
                let instance =
                    component::instantiate(&self.shared.registry, &declaration, &found.params)
                        .map_err(|error| {
                            located(error.to_string(), &error.file, Some(error.line))
                        })?;
                instances.retain(|i| i.declaration.alias != instance.declaration.alias);
                instances.push(instance);
            }
        }
        Ok(Prepared {
            found,
            page,
            layout,
            instances,
        })
    }

    /// Runs the components in declaration order. `Ok(None)`: one of them found nothing.
    pub async fn run(
        &self,
        prepared: &Prepared<'_>,
        table: &Table,
        store: &dyn PostStore,
    ) -> Result<Option<Vec<Outcome>>, RenderError> {
        let mut outcomes = Vec::with_capacity(prepared.instances.len());
        for instance in &prepared.instances {
            let ctx = RunContext {
                alias: &instance.declaration.alias,
                properties: &instance.properties,
                sources: &instance.sources,
                params: &prepared.found.params,
                table,
                page: &prepared.found.page,
                base_url: &self.shared.settings.base_url,
                store,
            };
            match instance.component.run(ctx).await {
                Ok(Outcome::NotFound) => return Ok(None),
                Ok(outcome) => outcomes.push(outcome),
                Err(message) => {
                    let declaration = &instance.declaration;
                    return Err(located(
                        format!(
                            "component \"{}\" failed: {message} (from {}:{})",
                            declaration.alias, declaration.file, declaration.line
                        ),
                        &declaration.file,
                        Some(declaration.line),
                    ));
                }
            }
        }
        Ok(Some(outcomes))
    }

    /// Renders the page, then its layout, with the components' variables in scope.
    pub fn render(
        &self,
        prepared: &Prepared<'_>,
        outcomes: Vec<Outcome>,
    ) -> Result<String, RenderError> {
        let generation = self.generation();
        let mut components = BTreeMap::new();
        let mut page_vars: Vec<(String, Value)> = Vec::new();
        for (instance, outcome) in prepared.instances.iter().zip(outcomes) {
            let vars = match outcome {
                Outcome::Vars(vars) => vars,
                Outcome::NotFound => serde_json::Map::new(),
            };
            for (key, value) in &vars {
                if key != "this" && !key.starts_with("__") {
                    page_vars.retain(|(k, _)| k != key);
                    page_vars.push((key.clone(), Value::from(Serde(value))));
                }
            }
            let object = ComponentObject {
                alias: instance.declaration.alias.clone(),
                name: instance.component.name().to_owned(),
                properties: instance.properties.clone(),
                vars,
            };
            components.insert(object.alias.clone(), Arc::new(object));
        }
        let state = RenderState {
            params: prepared.found.params.clone(),
            components,
            ..RenderState::default()
        };
        // `resources` assets go first in `{% styles %}` / `{% scripts %}` (F14).
        for object in state.components.values() {
            self.put_resources(&state, &object.vars);
        }
        let state = Arc::new(state);
        let mut ctx = vec![
            (
                "this".to_owned(),
                self.this(
                    &prepared.page,
                    prepared.layout.as_deref(),
                    &prepared.found.params,
                ),
            ),
            (
                "__render".to_owned(),
                Value::from_dyn_object(Arc::clone(&state)),
            ),
        ];
        ctx.extend(page_vars);
        let ctx = Value::from_pairs(ctx);
        let page_html = generation.render(&prepared.page.relative_path, &ctx)?;
        let Some(layout) = &prepared.layout else {
            return Ok(page_html);
        };
        *state
            .page_body
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(page_html);
        generation.render(&layout.relative_path, &ctx)
    }

    /// Puts the asset tags of a `resources` component into the `styles` and `scripts` placeholders.
    /// October bundles them into one combined file; October RS links each file (F14 divergence).
    fn put_resources(
        &self,
        state: &RenderState,
        vars: &serde_json::Map<String, serde_json::Value>,
    ) {
        use crate::component::resources::{SCRIPTS, STYLES};
        let url = |path: &str| {
            twig::escape_html(&format!(
                "{}/themes/{}/{}",
                self.shared.settings.base_url,
                self.shared.theme.name(),
                path
            ))
        };
        for path in vars
            .get(STYLES)
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if let Some(path) = path.as_str() {
                state.put(
                    "styles",
                    &format!("<link rel=\"stylesheet\" href=\"{}\">\n", url(path)),
                    Some("once-each"),
                );
            }
        }
        for script in vars
            .get(SCRIPTS)
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            let Some(path) = script.get("src").and_then(|v| v.as_str()) else {
                continue;
            };
            let kind = if script.get("module").and_then(serde_json::Value::as_bool) == Some(true) {
                " type=\"module\""
            } else {
                ""
            };
            state.put(
                "scripts",
                &format!("<script{kind} src=\"{}\"></script>\n", url(path)),
                Some("once-each"),
            );
        }
    }

    /// `this.page`, `this.param`, `this.layout`, `this.theme`, `this.environment`.
    fn this(&self, page: &TemplateFile, layout: Option<&TemplateFile>, params: &Values) -> Value {
        let page_value = settings_value(page, "pages/");
        let param = Value::from_pairs(
            params
                .iter()
                .map(|(k, v)| (k.clone(), v.clone().map_or(Value::from(()), Value::from))),
        );
        let theme = Value::from_pairs([("name".to_owned(), Value::from(self.shared.theme.name()))]);
        Value::from_pairs([
            ("page".to_owned(), page_value),
            ("param".to_owned(), param),
            (
                "layout".to_owned(),
                layout.map_or(Value::from(()), |l| settings_value(l, "layouts/")),
            ),
            ("theme".to_owned(), theme),
            (
                "environment".to_owned(),
                Value::from(self.shared.settings.environment.clone()),
            ),
        ])
    }

    fn error_reply(&self, error: &RenderError) -> Reply {
        let id = request_id();
        tracing::error!(target: "october_rs::render", request_id = %id, "{}", error.message);
        if !self.shared.settings.debug {
            return Reply {
                status: 500,
                html: true,
                body: production_error_page(&id),
                request_id: Some(id),
                headers: Vec::new(),
            };
        }
        let excerpt = match (&error.file, error.line) {
            (Some(file), Some(line)) => excerpt(&self.shared.theme, file, line),
            _ => String::new(),
        };
        Reply {
            status: 500,
            html: true,
            body: debug_error_page(error, &excerpt, &id),
            request_id: Some(id),
            headers: Vec::new(),
        }
    }
}

/// A page bound to its layout and component instances, ready to run.
pub struct Prepared<'e> {
    pub found: Match,
    pub page: Arc<TemplateFile>,
    pub layout: Option<Arc<TemplateFile>>,
    pub instances: Vec<Instance<'e>>,
}

fn not_found_match(table: &Table) -> Option<Match> {
    table.not_found_page().map(|route| Match {
        page: route.page.clone(),
        file: route.file.clone(),
        url: route.pattern.source.clone(),
        params: Vec::new(),
    })
}

/// `__SELF__`: a component with its alias, properties and variables; prints as its alias, as in
/// October (`data-request="{{ __SELF__ }}::onSubmit"`).
#[derive(Debug, Clone)]
pub struct ComponentObject {
    pub alias: String,
    pub name: String,
    pub properties: BTreeMap<String, String>,
    pub vars: serde_json::Map<String, serde_json::Value>,
}

impl Object for ComponentObject {
    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        match key.as_str()? {
            "alias" => Some(Value::from(self.alias.clone())),
            "name" => Some(Value::from(self.name.clone())),
            "properties" => Some(Value::from(Serde(&self.properties))),
            other => self.vars.get(other).map(|v| Value::from(Serde(v))),
        }
    }

    fn call_method(
        self: &Arc<Self>,
        _state: &mut minijinja::State<'_, '_>,
        method: &str,
        args: &[Value],
    ) -> Result<Value, Error> {
        match (method, args) {
            ("property", [name, ..]) => Ok(name
                .as_str()
                .and_then(|n| self.properties.get(n))
                .map_or(Value::from(()), |v| Value::from(v.clone()))),
            _ => Err(Error::from(ErrorKind::UnknownMethod)),
        }
    }

    fn render(self: &Arc<Self>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.alias)
    }
}

/// What `/` answers while the theme has no pages (F01).
pub const PLACEHOLDER_BODY: &str = "October RS is running";
pub const NOT_FOUND_BODY: &str = "Page not found";

fn plain(status: u16, body: &str) -> Reply {
    Reply {
        status,
        html: false,
        body: body.to_owned(),
        request_id: None,
        headers: Vec::new(),
    }
}

fn with_htm(name: &str) -> String {
    if name.ends_with(".htm") {
        name.to_owned()
    } else {
        format!("{name}.htm")
    }
}

fn located(message: String, file: &str, line: Option<usize>) -> RenderError {
    RenderError {
        message,
        file: Some(file.to_owned()),
        line,
    }
}

fn ini_value(value: &ini::Value) -> Value {
    match value {
        ini::Value::Scalar(scalar) => Value::from(scalar.value.clone()),
        ini::Value::List(items) if items.iter().all(|(key, _)| key.is_none()) => Value::from(
            items
                .iter()
                .map(|(_, s)| Value::from(s.value.clone()))
                .collect::<Vec<_>>(),
        ),
        ini::Value::List(items) => {
            Value::from_pairs(items.iter().enumerate().map(|(i, (key, s))| {
                (
                    key.clone().unwrap_or_else(|| i.to_string()),
                    Value::from(s.value.clone()),
                )
            }))
        }
    }
}

/// A template's settings as a map, plus `id` (path below its folder without `.htm`, `/` → `-`;
/// UNVERIFIED against October, F06).
fn settings_value(file: &TemplateFile, folder: &str) -> Value {
    let id = file
        .relative_path
        .strip_prefix(folder)
        .unwrap_or(&file.relative_path)
        .trim_end_matches(".htm")
        .replace('/', "-");
    let mut entries: Vec<(String, Value)> = vec![("id".to_owned(), Value::from(id))];
    for entry in &file.sections.settings.root {
        entries.push((entry.key.clone(), ini_value(&entry.value)));
    }
    Value::from_pairs(entries)
}

impl Generation {
    fn new(shared: &Arc<Shared>) -> Generation {
        let loaded: Arc<Mutex<HashMap<String, Arc<TemplateFile>>>> = Arc::default();
        let mut env = Environment::new();
        // Twig drops the first newline after a tag and keeps a template's final newline.
        if let Ok(syntax) = SyntaxConfig::builder()
            .trim_blocks(true)
            .keep_trailing_newline(true)
            .build()
        {
            env.set_syntax(syntax);
        }
        env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);
        // Each partial costs several MiniJinja levels (`with`, `include`, template); leave room so
        // our own limit of 32 partials is the one that fires.
        env.set_recursion_limit(MAX_PARTIAL_DEPTH as usize * 24 + 64);
        twig::configure(&mut env);
        functions::register(&mut env, shared);
        let loader_shared = Arc::clone(shared);
        let loader_loaded = Arc::clone(&loaded);
        env.set_loader(move |name: &str| load(&loader_shared, &loader_loaded, name));
        Generation { env, loaded }
    }

    fn is_stale(&self, theme: &Theme) -> bool {
        let loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        loaded.iter().any(|(name, file)| match split_name(name) {
            Some((kind, rest)) => theme
                .get(kind, rest)
                .map_or(true, |now| !Arc::ptr_eq(&now, file)),
            None => true,
        })
    }

    fn render(&self, name: &str, ctx: &Value) -> Result<String, RenderError> {
        self.env
            .get_template(name)
            .and_then(|template| template.render(ctx))
            .map_err(|error| self.describe(&error))
    }

    /// Maps a MiniJinja error to the original file and line, in the PRD's wording.
    fn describe(&self, error: &Error) -> RenderError {
        // Errors inside included templates arrive wrapped ("error in \"partials/x.htm\""); the
        // innermost MiniJinja error says what failed and where.
        let mut error = error;
        while let Some(inner) =
            std::error::Error::source(error).and_then(|s| s.downcast_ref::<Error>())
        {
            error = inner;
        }
        let detail = error
            .detail()
            .map_or_else(|| error.kind().to_string(), str::to_owned);
        // Loader errors already carry `file:line: reason`.
        if let Some((file, line)) = leading_location(&detail) {
            return located(detail.clone(), &file, Some(line));
        }
        let location = error.name().zip(error.line()).map(|(name, line)| {
            let first = self
                .loaded
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(name)
                .map_or(1, |file| file.sections.markup_first_line);
            (name.to_owned(), first + line - 1)
        });
        let Some((file, line)) = location else {
            return RenderError {
                message: detail,
                file: None,
                line: None,
            };
        };
        let message = if detail.starts_with("partial nesting") {
            format!("{detail} at {file}:{line}")
        } else if [
            "partial \"",
            "layout \"",
            "page \"",
            "content \"",
            "component \"",
        ]
        .iter()
        .any(|prefix| detail.starts_with(prefix))
        {
            format!("{detail} (from {file}:{line})")
        } else {
            format!("{file}:{line}: {detail}")
        };
        located(message, &file, Some(line))
    }
}

fn split_name(name: &str) -> Option<(Kind, &str)> {
    let (folder, rest) = name.split_once('/')?;
    let kind = match folder {
        "layouts" => Kind::Layout,
        "pages" => Kind::Page,
        "partials" => Kind::Partial,
        _ => return None,
    };
    Some((kind, rest))
}

/// `pages/x.htm:12: …` → (`pages/x.htm`, 12).
fn leading_location(detail: &str) -> Option<(String, usize)> {
    let (file, rest) = detail.split_once(':')?;
    split_name(file)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let line = digits.parse().ok()?;
    rest[digits.len()..]
        .starts_with(": ")
        .then(|| (file.to_owned(), line))
}

/// The MiniJinja loader: theme files by name, translated (ADR 0006).
fn load(
    shared: &Shared,
    loaded: &Mutex<HashMap<String, Arc<TemplateFile>>>,
    name: &str,
) -> Result<Option<String>, Error> {
    // A component's embedded default markup (ADR 0009), used when the theme has no override.
    if let Some(component) = name
        .strip_prefix("components/")
        .and_then(|rest| rest.strip_suffix("/default.htm"))
        .and_then(|component| shared.registry.get(component))
    {
        let translation = template::translate(component.default_markup(), 1);
        if let Some(unsupported) = translation.unsupported().next() {
            return Err(Error::new(
                ErrorKind::InvalidOperation,
                format!(
                    "default markup of {}: line {}: {}",
                    component.name(),
                    unsupported.line,
                    unsupported.reason
                ),
            ));
        }
        return Ok(Some(translation.source));
    }
    let Some((kind, rest)) = split_name(name) else {
        return Ok(None);
    };
    let file = match shared.theme.get(kind, rest) {
        Ok(file) => file,
        Err(ThemeError::Path(PathError::NotFound { .. })) => return Ok(None),
        Err(error) => return Err(Error::new(ErrorKind::InvalidOperation, error.to_string())),
    };
    if file.sections.code.is_some() {
        let first = shared
            .warned
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(file.relative_path.clone());
        if first {
            tracing::warn!(
                target: "october_rs::render",
                file = %file.relative_path,
                "the PHP code section is skipped; it does not run on October RS (ADR 0011)"
            );
        }
    }
    let translation = template::translate(&file.sections.markup, file.sections.markup_first_line);
    if let Some(unsupported) = translation.unsupported().next() {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            format!(
                "{}:{}: {}",
                file.relative_path, unsupported.line, unsupported.reason
            ),
        ));
    }
    loaded
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name.to_owned(), file);
    Ok(Some(translation.source))
}

static REQUESTS: AtomicU64 = AtomicU64::new(0);

/// 16 hex characters, unique per process and unpredictable enough to quote in a support request.
pub fn request_id() -> String {
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(REQUESTS.fetch_add(1, Ordering::Relaxed));
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    format!("{:016x}", hasher.finish())
}

/// Five lines around `line` of the original file (two before, two after), numbered.
fn excerpt(theme: &Theme, file: &str, line: usize) -> String {
    let Ok(text) = std::fs::read_to_string(theme.root().join(file)) else {
        return String::new();
    };
    let first = line.saturating_sub(2).max(1);
    text.lines()
        .enumerate()
        .skip(first - 1)
        .take(5)
        .map(|(i, content)| {
            let number = i + 1;
            let marker = if number == line { ">" } else { " " };
            format!("{marker}{number:>5} | {content}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn production_error_page(id: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head><meta charset=\"utf-8\"><title>Something went wrong</title></head>\n<body>\n<h1>Something went wrong</h1>\n<p>The page could not be displayed. Request ID: <code>{id}</code></p>\n</body>\n</html>\n"
    )
}

fn debug_error_page(error: &RenderError, excerpt: &str, id: &str) -> String {
    let location = match (&error.file, error.line) {
        (Some(file), Some(line)) => format!(
            "<p class=\"location\">{}:{line}</p>\n",
            twig::escape_html(file)
        ),
        (Some(file), None) => format!("<p class=\"location\">{}</p>\n", twig::escape_html(file)),
        _ => String::new(),
    };
    let excerpt = if excerpt.is_empty() {
        String::new()
    } else {
        format!(
            "<pre class=\"excerpt\">{}</pre>\n",
            twig::escape_html(excerpt)
        )
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head><meta charset=\"utf-8\"><title>Template error</title></head>\n<body>\n<h1>Template error</h1>\n<p class=\"message\">{}</p>\n{location}{excerpt}<p>Request ID: <code>{id}</code> · debug mode (APP_DEBUG=true)</p>\n</body>\n</html>\n",
        twig::escape_html(&error.message)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::component::MemoryStore;

    #[test]
    fn put_modes() {
        let state = RenderState::default();
        state.put("a", "1", None);
        state.put("a", "2", None);
        state.put("b", "x", None);
        state.put("b", "y", Some("replace"));
        state.put("c", "first", Some("once"));
        state.put("c", "second", Some("once"));
        assert_eq!(state.placeholder("a").as_deref(), Some("12"));
        assert_eq!(state.placeholder("b").as_deref(), Some("y"));
        assert_eq!(state.placeholder("c").as_deref(), Some("first"));
        assert_eq!(state.placeholder("d"), None);
    }

    #[test]
    fn request_ids_are_distinct_hex() {
        let a = request_id();
        let b = request_id();
        assert_ne!(a, b);
        assert_eq!(a.len(), 16);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    }

    /// Polls a future to completion; the memory store never waits.
    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        let mut future = std::pin::pin!(future);
        loop {
            if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut cx) {
                return value;
            }
        }
    }

    fn reply(engine: &Engine, path: &str) -> Reply {
        let store = MemoryStore::seed().unwrap();
        block_on(engine.reply(path, &store))
    }

    fn engine(pages: &[(&str, &str)]) -> (tempfile::TempDir, Engine) {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in pages {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let theme = Arc::new(Theme::open(dir.path()).unwrap());
        let router = Arc::new(Router::new(theme));
        let settings = Settings {
            base_url: String::new(),
            debug: true,
            environment: "testing".to_owned(),
        };
        (
            dir,
            Engine::new(router, settings, Arc::new(Registry::builtin())),
        )
    }

    #[test]
    fn thirty_two_partial_levels_render_and_thirty_three_stop() {
        let partial = "{% if n < limit %}{% partial \"p\" n=n + 1, limit=limit %}{% else %}{{ n }}{% endif %}";
        let (_dir, engine) = engine(&[
            (
                "pages/ok.htm",
                "url = \"/ok\"\n==\n{% partial \"p\" n=1, limit=32 %}",
            ),
            (
                "pages/deep.htm",
                "url = \"/deep\"\n==\n{% partial \"p\" n=1, limit=33 %}",
            ),
            ("partials/p.htm", partial),
        ]);
        let ok = reply(&engine, "/ok");
        assert_eq!((ok.status, ok.body.as_str()), (200, "32"));
        let deep = reply(&engine, "/deep");
        assert_eq!(deep.status, 500);
        assert!(
            deep.body.contains(
                "partial nesting deeper than 32 (possible recursion) at partials/p.htm:1"
            ),
            "{}",
            deep.body
        );
    }

    #[test]
    fn unsupported_constructs_are_reported_with_their_line() {
        let (_dir, engine) = engine(&[(
            "pages/x.htm",
            "url = \"/x\"\n==\n<p>a</p>\n{% spaceless %}x{% endspaceless %}",
        )]);
        let answer = reply(&engine, "/x");
        assert_eq!(answer.status, 500);
        assert!(
            answer
                .body
                .contains("pages/x.htm:4: `{% spaceless %}` is not translated"),
            "{}",
            answer.body
        );
    }

    const BLOG: &str = "url = \"/blog/:page?1\"\n\n[blogPosts]\npostsPerPage = 10\npageNumber = \"{{ :page }}\"\n==\n{% component \"blogPosts\" %}";
    const POST: &str = "url = \"/blog/post/:slug\"\n\n[blogPost]\nslug = \"{{ :slug }}\"\n==\n{% component \"blogPost\" %}";
    const NOT_FOUND: &str = "url = \"/404\"\n==\n<h1>Not found</h1>";

    fn slugs(body: &str) -> Vec<String> {
        body.split("/blog/post/")
            .skip(1)
            .filter_map(|rest| rest.split('"').next().map(str::to_owned))
            .collect()
    }

    #[test]
    fn blog_pages_list_ten_posts_newest_first() {
        let (_dir, engine) = engine(&[
            ("pages/blog.htm", BLOG),
            ("pages/blog/post.htm", POST),
            ("pages/404.htm", NOT_FOUND),
        ]);
        let names = |range: std::ops::RangeInclusive<i32>| -> Vec<String> {
            range.rev().map(|n| format!("demo-post-{n:02}")).collect()
        };
        let first = reply(&engine, "/blog");
        assert_eq!(first.status, 200);
        assert_eq!(slugs(&first.body), names(16..=25));
        assert!(first.body.contains("Page 1 of 3"), "{}", first.body);
        assert!(
            first.body.contains("href=\"/blog/2\">Older"),
            "{}",
            first.body
        );
        assert!(!first.body.contains("Newer"));
        let second = reply(&engine, "/blog/2");
        assert_eq!(slugs(&second.body), names(6..=15));
        assert!(
            second.body.contains("href=\"/blog\">Newer notes"),
            "{}",
            second.body
        );
        assert!(
            second.body.contains("href=\"/blog/3\">Older"),
            "{}",
            second.body
        );
        let third = reply(&engine, "/blog/3");
        assert_eq!(slugs(&third.body), names(1..=5));
        assert!(!third.body.contains("Older"));
        let fourth = reply(&engine, "/blog/4");
        assert_eq!(fourth.status, 200);
        assert!(slugs(&fourth.body).is_empty());
        assert!(
            fourth.body.contains("No posts found.") && fourth.body.contains("Page 4 of 3"),
            "{}",
            fourth.body
        );
    }

    #[test]
    fn resources_inject_assets_vars_and_headers() {
        let layout = "description = \"x\"\n\n[resources]\ncss[] = \"site.css\"\n==\n<head>{% styles %}</head>{% page %}<foot>{% scripts %}</foot>";
        let page = "url = \"/feed/:slug\"\nlayout = \"default\"\n\n[resources]\ncss[] = \"site.css\"\ncss[] = \"blocks/a.css\"\njs[] = \"app.js\"\nmodule[] = \"m.js\"\nvars[activeNav] = \"blog\"\nvars[slug] = \"{{ :slug }}\"\nheaders[Content-Type] = \"text/xml\"\n==\n{{ activeNav }}/{{ slug }}";
        let (_dir, site) = engine(&[("layouts/default.htm", layout), ("pages/feed.htm", page)]);
        let ok = reply(&site, "/feed/news");
        assert_eq!(ok.status, 200, "{}", ok.body);
        assert_eq!(
            ok.body,
            "<head><link rel=\"stylesheet\" href=\"/themes/".to_owned()
                + site.shared.theme.name()
                + "/assets/css/site.css\">\n<link rel=\"stylesheet\" href=\"/themes/"
                + site.shared.theme.name()
                + "/assets/css/blocks/a.css\">\n</head>blog/news<foot><script src=\"/themes/"
                + site.shared.theme.name()
                + "/assets/js/app.js\"></script>\n<script type=\"module\" src=\"/themes/"
                + site.shared.theme.name()
                + "/assets/js/m.js\"></script>\n</foot>"
        );
        assert_eq!(
            ok.headers,
            vec![("Content-Type".to_owned(), "text/xml".to_owned())]
        );
        let bad = "url = \"/bad\"\n\n[resources]\nheaders[Set-Cookie] = \"x=1\"\n==\nx";
        let (_bad_dir, bad_site) = engine(&[("pages/bad.htm", bad)]);
        assert_eq!(reply(&bad_site, "/bad").status, 500);
    }

    #[test]
    fn post_by_slug_and_unknown_slug_is_the_404_page() {
        let (_dir, blog) = engine(&[("pages/blog/post.htm", POST), ("pages/404.htm", NOT_FOUND)]);
        let found = reply(&blog, "/blog/post/demo-post-07");
        assert_eq!(found.status, 200);
        assert_eq!(
            found.body,
            "<article class=\"post\">\n    <h1 class=\"post__title\">A school piano that survived forty years</h1>\n    <p class=\"post__date\">7 January 2026</p>\n    <div class=\"post__content\"><p>The hall piano at a local primary school came in with three broken hammer shanks.</p><p>After new shanks, a full regulation and a tuning it is ready for another decade of assemblies.</p></div>\n</article>\n"
        );
        let missing = reply(&blog, "/blog/post/a-post-that-does-not-exist");
        assert_eq!(
            (missing.status, missing.body.as_str()),
            (404, "<h1>Not found</h1>")
        );
        // Without a 404 page, the plain answer.
        let (_dir, bare) = engine(&[("pages/blog/post.htm", POST)]);
        let missing = reply(&bare, "/blog/post/nope");
        assert_eq!(
            (missing.status, missing.body.as_str()),
            (404, NOT_FOUND_BODY)
        );
    }

    #[test]
    fn theme_partial_overrides_default_markup_and_page_sees_variables() {
        let page = "url = \"/\"\n\n[blogPosts posts]\npostsPerPage = 3\n==\n{% for post in posts %}{{ post.slug }};{% endfor %}|{% component \"posts\" %}|{% component \"posts\" postsPerPage=7 %}";
        let (_dir, engine) = engine(&[
            ("pages/home.htm", page),
            ("pages/blog/post.htm", POST),
            (
                "partials/posts/default.htm",
                "[{{ __SELF__ }} {{ __SELF__.name }} {{ __SELF__.property('postsPerPage') }} {{ __SELF__.posts|length }}]",
            ),
        ]);
        let answer = reply(&engine, "/");
        assert_eq!(
            answer.body,
            "demo-post-25;demo-post-24;demo-post-23;|[posts blogPosts 3 3]|[posts blogPosts 7 3]"
        );
    }

    #[test]
    fn invalid_properties_fail_at_page_load() {
        for value in ["0", "51"] {
            let page = format!("url = \"/\"\n\n[blogPosts]\npostsPerPage = {value}\n==\nx");
            let (_dir, invalid) = engine(&[("pages/home.htm", page.as_str())]);
            let answer = reply(&invalid, "/");
            assert_eq!(answer.status, 500);
            let expected = format!(
                "pages/home.htm:4: postsPerPage must be an integer from 1 to 50, found `{value}`"
            );
            assert!(
                answer.body.contains(&super::twig::escape_html(&expected)),
                "{}",
                answer.body
            );
        }
        let (_dir, archive) = engine(&[("pages/home.htm", "url = \"/\"\n\n[blogArchive]\n==\nx")]);
        let answer = reply(&archive, "/");
        assert!(
            answer
                .body
                .contains("pages/home.htm:3: unknown component `blogArchive`"),
            "{}",
            answer.body
        );
        let (_dir, ghost) = engine(&[(
            "pages/home.htm",
            "url = \"/\"\n==\n{% component \"ghost\" %}",
        )]);
        let answer = reply(&ghost, "/");
        assert!(
            answer.body.contains("component &quot;ghost&quot; is not declared on this page or its layout (from pages/home.htm:3)"),
            "{}",
            answer.body
        );
    }

    #[test]
    fn layout_components_render_too() {
        let (_dir, engine) = engine(&[
            (
                "layouts/default.htm",
                "[contactForm contact]\n==\n<main>{% page %}</main>{% component \"contact\" %}",
            ),
            (
                "pages/home.htm",
                "url = \"/\"\nlayout = \"default\"\n==\nhi",
            ),
        ]);
        let answer = reply(&engine, "/");
        assert!(
            answer.body.starts_with(
                "<main>hi</main><form class=\"contact-form\" data-request=\"contact::onSubmit\""
            ),
            "{}",
            answer.body
        );
    }

    fn ajax_request(
        handler: &str,
        fields: &[(&str, &str)],
        partials: &[&str],
    ) -> crate::ajax::AjaxRequest {
        crate::ajax::AjaxRequest {
            handler: handler.to_owned(),
            partials: partials.iter().map(|p| (*p).to_owned()).collect(),
            flash: true,
            fields: fields
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    const CONTACT: &str =
        "url = \"/contact\"\n\n[contactForm]\n==\n{% component \"contactForm\" %}";
    const RESULT: &str = "<p>Thanks, {{ name }}!</p>";

    #[test]
    fn contact_submission_stores_one_row_and_returns_partial_and_flash() {
        let (_dir, engine) = engine(&[
            ("pages/contact.htm", CONTACT),
            ("partials/contact/result.htm", RESULT),
        ]);
        let store = MemoryStore::default();
        let request = ajax_request(
            "contactForm::onSubmit",
            &[
                ("name", " Ann "),
                ("email", "ann@example.com"),
                ("message", "Hello"),
            ],
            &["contact/result"],
        );
        let response = block_on(engine.ajax("/contact", &request, &store));
        assert_eq!(response.status, 200);
        assert_eq!(
            response.to_json(),
            r#"{"__ajax":{"ok":true,"severity":"info","message":null,"invalid":[],"ops":[{"op":"partial","name":"contact/result","html":"<p>Thanks, Ann!</p>"},{"op":"flash","level":"success","text":"Thanks, your message was sent."}],"redirect":null}}"#
        );
        assert_eq!(store.stored().len(), 1);
        assert_eq!(store.stored()[0].name, "Ann");
        // A bare handler name finds the page's component.
        let bare = ajax_request(
            "onSubmit",
            &[("name", "B"), ("email", "b@example.com"), ("message", "x")],
            &[],
        );
        assert_eq!(block_on(engine.ajax("/contact", &bare, &store)).status, 200);
        assert_eq!(store.stored().len(), 2);
    }

    #[test]
    fn invalid_input_and_failed_writes_store_nothing() {
        let (_dir, engine) = engine(&[
            ("pages/contact.htm", CONTACT),
            ("partials/contact/result.htm", RESULT),
        ]);
        let store = MemoryStore::default();
        let request = ajax_request(
            "contactForm::onSubmit",
            &[
                ("name", "Ann"),
                ("email", "ann@example.com"),
                ("message", ""),
            ],
            &["contact/result"],
        );
        let response = block_on(engine.ajax("/contact", &request, &store));
        assert_eq!(response.status, 422);
        assert_eq!(
            response.invalid,
            vec![(
                "message".to_owned(),
                vec!["The message field is required.".to_owned()]
            )]
        );
        assert!(response.ops.is_empty());
        assert!(store.stored().is_empty());

        let failing = MemoryStore::failing();
        let request = ajax_request(
            "contactForm::onSubmit",
            &[
                ("name", "Ann"),
                ("email", "ann@example.com"),
                ("message", "Hi"),
            ],
            &["contact/result"],
        );
        let response = block_on(engine.ajax("/contact", &request, &failing));
        assert_eq!((response.status, response.severity), (500, "fatal"));
        assert_eq!(
            response.message.as_deref(),
            Some("Your message could not be sent. Please try again.")
        );
        assert!(response.ops.is_empty());
    }

    #[test]
    fn handler_names_are_checked_before_lookup() {
        let (_dir, engine) = engine(&[("pages/contact.htm", CONTACT)]);
        let store = MemoryStore::default();
        for name in ["onsubmit", "on-Submit", "__construct"] {
            let response = block_on(engine.ajax("/contact", &ajax_request(name, &[], &[]), &store));
            assert_eq!(
                (response.status, response.message.clone()),
                (400, Some(format!("invalid handler name `{name}`")))
            );
        }
        let response = block_on(engine.ajax(
            "/contact",
            &ajax_request("contactForm::onSend", &[], &[]),
            &store,
        ));
        assert_eq!(
            (response.status, response.message.as_deref()),
            (
                400,
                Some("AJAX handler 'contactForm::onSend' was not found.")
            )
        );
        let response = block_on(engine.ajax(
            "/contact",
            &ajax_request("ghost::onSubmit", &[], &[]),
            &store,
        ));
        assert_eq!(
            response.message.as_deref(),
            Some("AJAX handler 'ghost::onSubmit' was not found.")
        );
        assert!(store.stored().is_empty());
    }

    #[test]
    fn production_hides_internals_and_layout_handlers_are_found() {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in [
            (
                "layouts/default.htm",
                "[contactForm contact]\n==\n{% page %}",
            ),
            (
                "pages/home.htm",
                "url = \"/\"\nlayout = \"default\"\n==\nhi",
            ),
        ] {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let router = Arc::new(Router::new(Arc::new(Theme::open(dir.path()).unwrap())));
        let settings = Settings {
            base_url: String::new(),
            debug: false,
            environment: "production".to_owned(),
        };
        let engine = Engine::new(router, settings, Arc::new(Registry::builtin()));
        let store = MemoryStore::default();
        let ok = ajax_request(
            "onSubmit",
            &[("name", "A"), ("email", "a@example.com"), ("message", "x")],
            &[],
        );
        assert_eq!(block_on(engine.ajax("/", &ok, &store)).status, 200);
        let missing =
            block_on(engine.ajax("/", &ajax_request("contact::onSend", &[], &[]), &store));
        assert_eq!(
            (missing.status, missing.message.as_deref()),
            (400, Some(GENERIC_ERROR))
        );
        let partial = ajax_request(
            "onSubmit",
            &[("name", "A"), ("email", "a@example.com"), ("message", "x")],
            &["nope"],
        );
        let failed = block_on(engine.ajax("/", &partial, &store));
        assert_eq!(
            (failed.status, failed.message.as_deref()),
            (500, Some(GENERIC_ERROR))
        );
    }

    #[test]
    fn framework_tags_point_at_the_vendored_client() {
        let (_dir, engine) = engine(&[(
            "pages/home.htm",
            "url = \"/\"\n==\n{% framework %}\n{% framework extras %}\n",
        )]);
        assert_eq!(
            reply(&engine, "/").body,
            "<script src=\"/october-rs/larajax/3.1.0/framework.js\"></script><script src=\"/october-rs/larajax/3.1.0/framework-bundle.js\"></script>\n<link rel=\"stylesheet\" property=\"stylesheet\" href=\"/october-rs/larajax/3.1.0/framework-extras.css\">"
        );
    }

    #[test]
    fn every_known_filter_is_registered() {
        let (_dir, engine) = engine(&[("pages/home.htm", "url = \"/\"\n==\nx")]);
        let generation = engine.generation();
        for name in crate::template::filters::KNOWN {
            let result = generation
                .env
                .render_str(&format!("{{{{ x|{name} }}}}"), minijinja::context! {});
            if let Err(error) = result {
                assert_ne!(
                    error.kind(),
                    ErrorKind::UnknownFilter,
                    "`|{name}` is listed but not registered"
                );
            }
        }
        let missing = generation
            .env
            .render_str("{{ x|definitely_not_a_filter }}", minijinja::context! {});
        assert_eq!(
            missing.err().map(|e| e.kind()),
            Some(ErrorKind::UnknownFilter)
        );
        assert_eq!(
            generation
                .env
                .render_str(
                    "{{ '# Hi'|md }}|{{ 'x/y.css'|app }}",
                    minijinja::context! {}
                )
                .unwrap(),
            "<h1>Hi</h1>|/x/y.css"
        );
    }
}
