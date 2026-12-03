# October RS — Technical design

- Status: Draft for review (architect, rust-specialist, security-specialist, qa-engineer)
- Date: 2026-12-03
- Requirements: `docs/PRD.md` · Decisions: `docs/adr/` · Rules: `.claude/skills/october-rs-arch/SKILL.md`

October RS serves an unmodified October theme from one Rust binary by parsing theme files at runtime,
translating October's Twig dialect into MiniJinja, and running a small set of Rust components on top
of Laravel Rust, which is kept behind a single adapter module.

## 1. Goals and non-goals

**Goals**
- Render `themes/demo/` with output equal to October v4 for every reference fixture (after the
  normalizations in `docs/qa/test-plan.md`).
- Keep October's theme workflow: edit a file, reload, see the change.
- Report every construct that cannot run, with file, line and reason.
- Produce a fair, reproducible benchmark against October v4.

**Non-goals** (PRD Section 7): backend, Tailor, plugins and Marketplace, executing PHP, multisite,
`{% cache %}`, authentication, deployment.

## 2. System overview

```mermaid
flowchart TB
  subgraph cli[october-rs-cli]
    serve[serve] --- compat_cmd["compat:check"] --- tools["routes · theme:inspect · template:translate · migrate · seed"]
  end
  subgraph lib[october-rs library]
    framework["framework<br/>only module using Laravel Rust"]
    routing[routing]
    ajax[ajax]
    render["template::render<br/>render pipeline"]
    component[component]
    template["template<br/>Twig → MiniJinja"]
    theme["theme<br/>parse · cache · path safety"]
    compat[compat]
  end
  lr[("Laravel Rust<br/>Axum + Tokio, pinned =0.x.y")]
  fs[("theme folder")]
  db[(SQLite)]
  serve --> framework
  compat_cmd --> compat
  framework --> lr
  framework --> routing
  framework --> ajax
  routing --> render
  ajax --> render
  ajax --> component
  render --> template
  render --> component
  component --> framework
  template --> theme
  routing --> theme
  compat --> theme
  compat --> template
  theme --> fs
  framework --> db
```

Dependency direction and module rules: ADR 0003 and the `october-rs-arch` skill. `theme`, `template`,
`routing` (matching) and `compat` are pure and testable without a server.

## 3. Request lifecycles

### Page request

```mermaid
sequenceDiagram
  participant B as Browser
  participant F as framework (Laravel Rust)
  participant R as routing
  participant T as theme cache
  participant C as components
  participant P as render pipeline (MiniJinja)
  B->>F: GET /blog/2
  F->>R: match("/blog/2")
  R->>T: route table (rebuilt if pages changed)
  R-->>F: page blog.htm, params {page: 2}
  F->>C: instantiate page + layout components, resolve {{ :page }}
  C-->>F: variables, assets
  F->>P: render page markup (collect put blocks, assets)
  P->>T: translated templates (stat if older than 250 ms)
  F->>P: render layout with __page()
  P-->>F: HTML
  F-->>B: 200 text/html
```

### AJAX request

Same route match and component instantiation, then: verify CSRF → validate handler name
(`^on[A-Z][A-Za-z0-9]*$`) → resolve `alias::onX` in the registry → run with a 5 s timeout → render
requested partials through the same pipeline → serialize the response in October's AJAX format
(`docs/product/parity/ajax.md`). ADR 0010.

## 4. Components of the design

### 4.1 Theme loading (`theme`) — ADRs 0004, 0005

- `TemplateFile { kind, path, settings, code, markup, markup_first_line }`; settings keep line numbers.
- Startup scan parses every template; cache keyed by canonical path with mtime and size; metadata
  re-check at most every 250 ms per file; `pages/` listing re-read at most once per second.
- `resolve(kind, name) -> Result<CanonicalPath>` is the only way to turn a name into a path; it enforces
  the theme-root prefix and refuses escaping symlinks.
- Limits: 1 MB per file, 2,000 template files.

### 4.2 Translation (`template`) — ADR 0006

- Lexer over markup → token stream with spans; rewriter emits line-preserving output, a column map,
  and diagnostics.
- One MiniJinja `Environment` per theme with October RS functions (`__partial_template`,
  `__content`, `__component_template`, `__component`, `__page`, `__placeholder`,
  `__has_placeholder`, `__put_value`, `__framework`, `__styles`, `__scripts`, `__meta`, `__flash`),
  filters (`__put`, `__pairs`, `page`, `theme`, `media`, `raw`), tests (`empty`),
  autoescape on, a Twig-compatible formatter, loader backed by the theme cache. F03 ships the
  translator and the Twig layer (`template::twig::configure`); F05 registers the October functions.
- Verified by the spike in `docs/adr/spikes/minijinja/` (MiniJinja 3.1.0).

### 4.3 Routing (`routing`) — ADR 0007

- Segment trie compiled from page `url` settings; parameters: required, optional, default, regex.
- Immutable route table swapped with `ArcSwap` when pages change; conflict list kept alongside.
- `url_for(page, params)` for `|page`.

### 4.4 Rendering (`template::render`) — ADR 0008

The render pipeline lives inside the `template` module (`template::render`), so the module list and
dependency direction in the `october-rs-arch` skill stay unchanged.

- `RenderContext` stored as a MiniJinja render-local extension: params, `this.*`, component
  variables, placeholder buffers, asset lists, flash, partial depth, request ID.
- Page first, then layout. Safe-output functions listed in ADR 0008 and in the threat model.

### 4.5 Components (`component`) — ADR 0009

- `Component` trait with `properties`, `default_markup`, `on_run`, `handlers`, `handle`.
- Static `ComponentRegistry` with `blogPosts`, `blogPost`, `contactForm`.
- Property validation at load; `{{ :param }}` resolution per request; theme override at
  `partials/<alias>/default.htm`; default markup shared with the October v4 twin (ADR 0013).

### 4.6 AJAX (`ajax`) — ADR 0010

- Protocol from captures; client script is the MIT-licensed Larajax client, pinned and vendored
  unmodified.
- CSRF on every request, 1 MB body limit, 5 s handler timeout.

### 4.7 compat:check (`compat`) — ADR 0012

- Aggregates loader errors, code sections (ADR 0011), translator diagnostics, route conflicts and
  unknown components. Text and JSON output; exit codes 0 / 2 / 1.

### 4.8 Framework adapter (`framework`) — ADR 0003

- Owns: server start, catch-all route and static asset routes, configuration from the environment,
  SQLite connection and migrations, CSRF/session, logging setup, request IDs.
- Exposes October RS types only: `Config`, `RequestContext`, `Response`, `Db`, `Server`.

## 5. Data

| Table | Columns | Used by |
| --- | --- | --- |
| `demo_posts` | id, title, slug (unique), excerpt, content_html, published_at | `blogPosts`, `blogPost`, twin |
| `demo_messages` | id, name, email, message, created_at | `contactForm::onSubmit`, twin |

Migrations are Rust files compiled into the binary (Laravel Rust); the seed inserts 25 fixed posts.
Natively the tables live in SQLite; in the cluster both editions use MariaDB (`october_rs`, and `october_v4`
for the twin plugin), seeded from the same definition (ADR 0019). Ordering always ends with `id desc`.

## 6. Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `OCTOBER_RS_PORT` | `8080` | Listen port |
| `OCTOBER_RS_THEME` | `themes/demo` | Theme folder |
| `OCTOBER_RS_DATABASE` | `storage/october-rs.sqlite` | SQLite file |
| `DATABASE_URL`, `APP_KEY`, `APP_ENV`, `APP_DEBUG`, `APP_URL`, `SERVER_HOST`, `SERVER_PORT`, `SESSION_DRIVER` | ADR 0021 | Laravel Rust's own variables, read by the binary. `OCTOBER_RS_PORT` and `OCTOBER_RS_DATABASE` are script conveniences; `OCTOBER_RS_THEME` is read by October RS |

## 7. Errors and observability

- Typed errors per module (`thiserror`); theme errors carry path, line and column; `anyhow` only in the CLI.
- Debug mode: error page with original file, line, 5-line excerpt. Production: generic 500 with a
  request ID; details only in logs.
- `tracing` with structured fields; every request logs method, path, matched page, status, duration,
  request ID. Security events (path escape attempts, CSRF failures, rejected handler names) use a
  `security` target.

## 8. Security

Full model in `docs/security/threat-model.md` (security-specialist). Design-level controls:

| Threat | Control | Where |
| --- | --- | --- |
| Path traversal via partial, content or asset names | canonical-prefix check, symlink refusal | `theme::resolve` |
| Script injection through variables | autoescape on; short, listed set of safe-output functions | `template`, ADR 0008 |
| Forged AJAX requests | CSRF on every AJAX request; handler-name allow-list | `ajax`, ADR 0010 |
| Resource exhaustion | file size and count limits, partial depth 32, body 1 MB, handler timeout 5 s, regex size limit | `theme`, `render`, `ajax`, `routing` |
| Information leaks | no paths, source or traces in production responses | `framework` |
| Supply chain | pinned versions, `cargo deny`, `cargo audit`, new-crate review | CI |
| Running theme-supplied code | PHP code sections never executed | ADR 0011 |

## 9. Performance

- Steady state: no parsing or translation on the hot path; one metadata check per used file per
  250 ms; route match in microseconds; MiniJinja render from cached templates.
- Database: prepared, parameterized queries; posts list limited by `postsPerPage` (≤ 50).
- No blocking I/O on Tokio workers (`spawn_blocking` for file reads).
- Measured, not assumed: `benchmarks/` per ADR 0014; micro-benchmarks for translator and router in
  `cargo bench` with the targets in the PRD.

## 10. Testing strategy

| Level | What | Owner |
| --- | --- | --- |
| Unit | parser, INI, lexer, rewriter, router, URL generation, property validation | rust-specialist |
| Property | section splitter, INI, lexer never panic; translation preserves line count | rust-specialist |
| Golden | render fixtures vs October v4 captures (`october-parity` skill) | qa-engineer, laravel-specialist |
| compat corpus | `tests/fixtures/compat/*` vs `expected-report.json` | qa-engineer |
| HTTP | `init.sh` server, curl-level checks per contract item | evaluator skill |
| Browser | Playwright: AJAX form without reload, console errors, axe accessibility | qa-engineer |
| Security | traversal, CSRF, handler names, production error content | security-specialist |
| E2E in cluster | both editions at 1, 2, 3 pods: pages, HTML parity, 50 AJAX submissions across replicas (F13) | qa-engineer, platform-engineer |
| Benchmark | ADR 0018 matrix in the k3d cluster (F11) | qa-engineer, platform-engineer |

Normalizations for golden comparisons are listed only in `docs/qa/test-plan.md`.

## 11. Deployment topology for E2E and benchmark (ADR 0018–0020)

```mermaid
flowchart LR
  subgraph server["k3d server node"]
    traefik["Traefik ingress"]
    db[("MariaDB<br/>october_v4 · october_rs")]
    load["oha Job"]
    ms["metrics-server"]
  end
  subgraph agents["3 agent nodes (one app pod each)"]
    p1["PHP pod<br/>php-fpm + nginx<br/>1 CPU / 1 GiB"]
    r1["Rust pod<br/>october-rs<br/>1 CPU / 1 GiB"]
  end
  load -->|"php.octoberbench.localhost<br/>rust.octoberbench.localhost"| traefik
  traefik --> p1
  traefik --> r1
  p1 --> db
  r1 --> db
```

- One edition runs at a time; the other is scaled to 0. Replica counts 1, 2, 3 are set by
  `scripts/k8s/deploy.sh`; no HPA.
- Sessions, CSRF tokens and flash messages are shared through MariaDB with one key per edition, so
  round-robin load balancing never breaks the AJAX form (ADR 0020).
- Native development (`init.sh`, SQLite) and the cluster run the same binary; only configuration differs.

## 12. Delivery plan

Waves from PRD Section 8: W1 F01 → W2 F02, F03, F06 → W3 F04 → W4 F05 → W5 F07 → W6 F08, F09 →
W7 F10 → W8 F12 → W9 F11, F13. The F03 spike (MiniJinja assumptions) runs first inside wave 2, because a failure
there changes ADR 0006 and everything after it.

## 13. Open questions

| # | Question | Owner | Needed by |
| --- | --- | --- | --- |
| Q1 | ~~Laravel Rust version, CSRF/session API~~ Resolved 2026-12-03 (ADR 0021): `=0.1.5`, cookie sessions with shared `APP_KEY`, `PreventRequestForgery` (419) | — | — |
| Q2 | ~~License of the Larajax client script~~ Resolved 2026-12-03: MIT (ADR 0010); confirm the LICENSE inside the pinned npm tarball when vendoring | rust-specialist | F08 implementation |
| Q3 | October v4 behavior for undefined variables, route precedence, `==` edge cases | laravel-specialist (captures) | F02–F05 specs |
| Q4 | ~~MiniJinja extensions in nested filter blocks; `\|items`~~ Resolved 2026-12-03 by the spike in `docs/adr/spikes/minijinja/`: both yes; partials must use `{% include %}`; Twig-compatible formatter needed (ADR 0006 updated) | — | — |
| Q5 | ~~Benchmark machine~~ Resolved 2026-12-03: local k3d cluster on the Mac mini, 1/2/3 pods per edition (ADR 0018, superseding 0014) | — | — |
| Q7 | ~~Sessions across replicas~~ Resolved 2026-12-03 (ADR 0021): cookie session driver, same `APP_KEY` on every pod | — | — |
| Q8 | ~~Docker engine and VM size~~ Resolved 2026-12-03: Docker Desktop, 12 CPUs, memory raised from 7.7 GB to 12 GB (Mac mini: 12 cores, 24 GB) | — | — |
| Q6 | ~~October v4 license for the local reference install~~ Resolved 2026-12-03: free account license, key in the git-ignored `.env` (`OCTOBER_LICENSE_KEY`) | — | — |
