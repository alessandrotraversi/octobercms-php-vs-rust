# 0003 — Two-crate workspace; Laravel Rust only behind `framework`

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, rust-specialist

## Context

Laravel Rust (`laravel-rust` on crates.io, 0.1.5 when this was written) shipped its first public beta
on 1 December 2026 and warns that releases before 1.0 may change APIs and configuration. Stable is
planned after six to eight weeks of feedback, which falls inside the PoC. It is built on Axum and
Tokio, renders views with MiniJinja, and treats packages as Cargo crates registered through service
providers at compile time. Most October RS logic (parsing, translation, routing, compat analysis) has
nothing to do with HTTP.

## Decision

1. **Workspace:** in `rust/` (ADR 0016): `rust/crates/october-rs` (library) and `rust/crates/october-rs-cli` (binary `october-rs`).
   Module layout as in the `october-rs-arch` skill: `theme`, `template`, `routing`, `component`, `ajax`,
   `compat`, `framework`.
2. **Isolation:** only `rust/crates/october-rs/src/framework/` names Laravel Rust types. It exposes October RS
   types to the rest: `RequestContext`, `Response`, `Db`, `Config`, and `Server::run`. A CI check
   (`grep` in a test) fails if `laravel::` appears elsewhere.
3. **Pure core:** `theme`, `template`, `routing`, `compat` take strings and paths, return values or
   typed errors, and run without a server, a database or Tokio.
4. **Pinning:** `laravel-rust = "=0.x.y"`, the Rust toolchain (≥ 1.99) pinned in the root `mise.toml` (ADR 0017),
   `Cargo.lock` committed. Upgrading the framework is a deliberate commit that touches `framework`
   and its tests only.
5. **What we use from Laravel Rust:** HTTP server and middleware, configuration from environment,
   database connection and migrations for SQLite, CSRF/session support if it fits ADR 0010, logging
   and testing helpers. We do **not** use its view layer for theme rendering: October RS owns its
   MiniJinja environment (ADR 0006), because theme templates are loaded from the theme folder with
   October semantics, not from `resources/views`.
6. **Never guess an API:** every Laravel Rust call is checked against https://laravel.com/rust/docs or
   the crate source, and the spec cites it.

## Alternatives

- Plain Axum without Laravel Rust: less risk, but drops the premise of the proposal (October on
  Laravel Rust) and the Laravel Cloud story.
- Use Laravel Rust everywhere, including its view engine: less code, but every framework change would
  ripple through the theme logic, and its view loader does not know October's file format.
- One crate: simpler build, but the CLI's `anyhow` and the library's typed errors blur, and
  `compat:check` would pull in the server.

## Consequences

- A breaking Laravel Rust release costs one module, which keeps the beta risk bounded.
- Some glue code duplicates what the framework offers (our own render context, our own router).
- If Laravel Rust's API proves unsuitable for a need, `framework` can fall back to Axum directly for
  that need through a new ADR, without touching the core.

## Deferred

Using Laravel Rust's package/service-provider model for October plugins (ADR 0015).
