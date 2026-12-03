# 0021 — Configuration uses Laravel Rust's own variables; facts checked in 0.1.5

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, rust-specialist

## Context

Design-doc questions Q1 (version to pin, CSRF/session API) and Q7 (sessions across replicas) needed
answers from the framework itself. Laravel Rust 0.1.5 was inspected on 2026-12-03 from its crates.io
sources (`laravel-rust`, `laravel-rust-http`, `laravel-rust-core`) and the guides it ships in `docs/`.

## Facts (laravel-rust 0.1.5)

| Topic | Fact |
| --- | --- |
| Version | `laravel-rust = "=0.1.5"`, MIT, `rust-version = 1.99`, edition 2024, source `github.com/laravel/rust-framework` |
| Features | default `inertia` + `minijinja` (MiniJinja **2**); `database-sqlite`, `database-mysql` (sqlx), `database-postgres`, `redis`, … |
| App | `Application::configure().with_routing(..).run()`; handlers are Axum handlers |
| Catch-all | `route.fallback(handler)` handles every unmatched URI in the `web` group; files in `public/` are served before it |
| Env | `APP_ENV` (default production), `APP_DEBUG`, `APP_URL`, `APP_KEY`, `DATABASE_URL`, `DB_CONNECTION`, `SERVER_HOST` (default 127.0.0.1), `SERVER_PORT` (default 8000) |
| Sessions | `SESSION_DRIVER`: `cookie` (default, always encrypted with `APP_KEY`), `file`, `database`, `redis`, `memory`; cookie limit 4 KB |
| Console | the application binary runs the framework commands: `migrate` (asks for confirmation when `APP_ENV` is production or unset; `--force` skips), `migrate:fresh`, `db:seed`, `key:generate` |
| Hosts | `TrustHosts` (global middleware) answers `400` to any `Host` other than `APP_URL`'s host or its subdomains, except when `APP_ENV` is `local` or `testing`; configurable with `MiddlewareConfig::trust_hosts` |
| Toolchain | builds and runs with Rust 1.97 using `cargo --ignore-rust-version` (checked 2026-12-03); the declared minimum stays 1.99 |
| CSRF | `PreventRequestForgery` in the `web` group: non-GET requests pass with `Sec-Fetch-Site: same-origin`, otherwise need the session token in `_token`, `X-CSRF-TOKEN` or `X-XSRF-TOKEN`; failure → `419`; sets an `XSRF-TOKEN` cookie; `csrf_token()` / `csrf_field()` helpers |

## Decision

1. **Pin `laravel-rust = "=0.1.5"` with `default-features = false`** and features
   `database-sqlite`, `database-mysql`. Inertia is not used; MiniJinja comes from our own direct
   dependency on **minijinja 3** (ADR 0006, spike), so the framework's MiniJinja 2 is not compiled in.
2. **Use the framework's variables** where they exist; October RS adds only what is October-specific:

   | Variable | Owner | Default (native) | Cluster |
   | --- | --- | --- | --- |
   | `OCTOBER_RS_THEME` | October RS | `themes/demo` | `/app/themes/demo` |
   | `DATABASE_URL` | Laravel Rust | `sqlite://storage/october-rs.sqlite?mode=rwc` (set by `init.sh` from `OCTOBER_RS_DATABASE`) | `mysql://…/october_rs` from a Secret |
   | `APP_KEY` | Laravel Rust | generated once into `.env` by `october-rs key:generate` (framework command) | Secret, same on every pod |
   | `APP_ENV`, `APP_DEBUG` | Laravel Rust | `local`, `true` | `production`, `false` |
   | `APP_URL` | Laravel Rust | `http://127.0.0.1:8080` | ingress host |
   | `SERVER_HOST`, `SERVER_PORT` | Laravel Rust | `127.0.0.1`, `8080` (from `OCTOBER_RS_PORT` in `init.sh`) | `0.0.0.0`, `8080` |
   | `SESSION_DRIVER` | Laravel Rust | `cookie` | `cookie` |

   `OCTOBER_RS_PORT` and `OCTOBER_RS_DATABASE` remain script conveniences only; the binary reads the
   framework variables. This replaces `OCTOBER_RS_DATABASE_URL`, `OCTOBER_RS_KEY` and `OCTOBER_RS_ENV`
   mentioned in earlier documents.
3. **Sessions across replicas (refines ADR 0020):** October RS uses the `cookie` session driver with
   one `APP_KEY` shared by all pods. Sessions hold only the CSRF token and flash messages, far below
   4 KB. No session table is needed; MariaDB stays for content and the contact form.
4. **CSRF:** the framework's `PreventRequestForgery` is the mechanism. The October AJAX parity spec
   decides how October's client sends the token (header or field) and which status October v4 returns
   on failure; if October returns something other than `419`, the `ajax` module maps it.
5. **Catch-all:** the page router (ADR 0007) is registered with `route.fallback(...)`.

## Consequences

- Kubernetes probes and the load generator must send the ingress host as `Host` (or `framework` trusts the
  pod's own hostnames as well); F12 decides, and `init.sh` sets `APP_URL` to the address it serves.

- Fewer custom variables; operators who know Laravel recognize the configuration.
- Tests must cover the `Sec-Fetch-Site: same-origin` bypass: a CSRF-rejection test sends no such header.

## Deferred

Re-checking these facts at every Laravel Rust upgrade (ADR 0003, pinning rule).
