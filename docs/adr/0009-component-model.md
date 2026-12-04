# 0009 — `Component` trait, static registry, overridable default markup

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, rust-specialist, laravel-specialist

## Context

October components are declared in a template's settings section (`[blogPosts posts]` with
properties), rendered with `{% component "posts" %}`, expose variables to the page, can add assets,
and can define AJAX handlers. Their default markup lives with the component and can be overridden by
a theme partial at `partials/<alias>/default.htm`. Laravel Rust packages register through service
providers at compile time; there is no runtime loading. The PoC needs three components: `blogPosts`,
`blogPost`, `contactForm`.

## Decision

1. **Trait** (in `component`, no Laravel Rust types):

   ```rust
   pub trait Component: Send + Sync + 'static {
       fn name(&self) -> &'static str;                       // "blogPosts"
       fn properties(&self) -> &'static [PropertySpec];      // name, type, default, range
       fn default_markup(&self) -> &'static str;             // embedded default.htm
       async fn on_run(&self, ctx: &mut ComponentContext) -> Result<(), ComponentError>;
       fn handlers(&self) -> &'static [&'static str] { &[] } // ["onSubmit"]
       async fn handle(&self, handler: &str, ctx: &mut AjaxContext) -> Result<AjaxOutcome, ComponentError>;
   }
   ```

   (Final signatures are fixed in the F07 spec; async-in-trait or boxed futures per the Rust version.)
2. **Registry:** a `ComponentRegistry` built at startup from a static list; `framework` wires it in.
   Unknown component names in a theme are load errors and `compat:check` findings.
3. **Properties:** validated against `PropertySpec` when the page loads (type, range, allowed values);
   `{{ :param }}` values resolve per request from URL parameters. Errors name the page and line.
4. **Markup:** `{% component "alias" %}` renders `partials/<alias>/default.htm` from the theme if it
   exists, otherwise the component's embedded default markup, with the component's variables in scope.
5. **Data access** goes through the `Db` type from `framework` (SQLite in the PoC); queries are
   parameterized.
6. **Default markup files** are shared byte for byte with the October v4 twin (ADR 0013).

## Alternatives

- Components as Laravel Rust service providers directly: couples the core to the beta framework.
- Components as WASM modules now: right for third-party plugins later (ADR 0015), too much for three
  first-party components.

## Consequences

- Adding a component is a Rust change and a rebuild; that is acceptable for first-party components
  and is the reason ADR 0015 exists.
- Components are testable without HTTP through `ComponentContext::for_test`.

## Deferred

Component partials other than `default.htm`, `onRender` / `onInit` hooks beyond `on_run`, component
settings forms for a backend.

## Amendments

- 2026-12-04 (F07): final shape. `Component::run(RunContext) -> BoxFuture<Result<Outcome, String>>`
  (boxed futures keep the trait object-safe; no `async-trait` dependency). `Outcome::Vars` exposes
  variables to the page and to `__SELF__`; `Outcome::NotFound` hands the request to the theme's 404
  page. Data comes through a `PostStore` trait: `framework::store::DbStore` (Laravel Rust queries,
  ordered by `published_at, id`) in the server, `MemoryStore` (the shared seed) in tests. Properties
  are validated when the page is prepared; written values out of range fail with file, line and the
  allowed values; values from URL parameters fall back to the default. Components declared in the
  layout run too; the page wins on a shared alias. `__SELF__` is a MiniJinja object that prints as
  its alias and has `alias`, `name`, `properties`, `property(name)` and the exposed variables.
  Default markup is embedded straight from `shared/component-markup/` with `include_str!`; only the
  PHP twin needs a copy (ADR 0013). `{% component "x" prop=v %}` overrides the properties the markup
  sees, not what `run` already loaded. Rendering is no longer moved to a blocking task: one request
  renders in well under a millisecond, and the components' queries are async.
