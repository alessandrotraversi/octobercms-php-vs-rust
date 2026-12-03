# Spec: Project Foundation and Server

## 1. Technical Overview

**What.** The Rust edition's foundation: the Cargo workspace in `rust/` with the `october-rs` library and
the `october-rs-cli` binary, the `framework` adapter that is the only code touching Laravel Rust, the
configuration read from the environment, the database layer for SQLite (native) and MariaDB (cluster)
with migrations and an idempotent seed for the demo tables, a placeholder HTTP surface, the quality
gates (`scripts/gates.sh`, `rust/deny.toml`) and working `init.sh` / `stop.sh`.

**Why.** Every later feature plugs into this skeleton: F02 needs the configured theme folder, F06 and F07
need the demo data, F12 needs a binary that runs unchanged in a container against MariaDB. Pinning
Laravel Rust (beta, 0.x) behind one module keeps the cost of its breaking changes bounded (ADR 0003).

**Scope.**

**Included:**
- Workspace, toolchain via `mise.toml` (ADR 0017), `laravel-rust = "=0.1.5"` with
  `default-features = false`, features `database-sqlite` and `database-mysql` (ADR 0021).
- Module skeleton from the `october-rs-arch` skill: `theme`, `template`, `routing`, `component`, `ajax`,
  `compat` as empty modules with a doc comment naming their future feature; `framework` implemented.
- Configuration: `OCTOBER_RS_THEME` (October RS), Laravel Rust's `APP_*`, `DATABASE_URL`,
  `SERVER_HOST`/`SERVER_PORT`, `SESSION_DRIVER` (ADR 0021); `init.sh` derives them from
  `OCTOBER_RS_PORT`, `OCTOBER_RS_THEME`, `OCTOBER_RS_DATABASE`.
- Startup checks with the PRD's exact error messages (theme folder, port, database).
- Migrations and seed for `demo_posts` and `demo_messages`; one seed definition shared with the PHP
  edition (`shared/seed/demo-posts.json`, ADR 0019).
- HTTP: `GET /` placeholder ("October RS is running") until F05 replaces it; `GET /up` health route
  (used later by F12 probes).
- A placeholder `themes/demo/` folder so the default configuration starts (F10 fills it).
- `scripts/init.sh`, `scripts/stop.sh`, `scripts/gates.sh` working against the workspace.

**Input contracts (Consumes):** none.

**Output contracts (Provides):**
- Configured theme folder path, validated at startup, available to the rest of the library as
  `Config::theme_path` (F02).
- SQLite / MariaDB schema and seed data for `demo_posts` and `demo_messages` (F06, F07).
- `Db` handle exposed by `framework` to the library, and the `demo_posts` rows (F07).
- A container-ready binary: reads `DATABASE_URL` and `APP_KEY`, runs `migrate --force` and `db:seed --force`
  against MariaDB (F12).

**Deferred:** none (no Core/Full split in the PRD).

## 2. Architecture Impact

| Path | Role |
| --- | --- |
| `rust/Cargo.toml` | workspace, shared lints and profiles |
| `rust/deny.toml` | `cargo deny` policy |
| `rust/crates/october-rs/` | library: config, startup checks, framework adapter, empty future modules, migrations, seeders |
| `rust/crates/october-rs-cli/` | binary `october-rs`: builds the application from the library and runs it |
| `shared/seed/demo-posts.json` | the 25 demo posts, single source for both editions |
| `themes/demo/` | placeholder theme folder (README only) until F10 |
| `scripts/init.sh`, `scripts/stop.sh`, `scripts/gates.sh` | already present; adjusted only if implementation shows a gap |

```mermaid
graph TD
    CLI["october-rs-cli main"] --> APP["october_rs::framework::application"]
    APP --> CFG["october_rs::config (OCTOBER_RS_THEME + framework env)"]
    APP --> CHK["october_rs::startup checks"]
    APP --> LR["laravel-rust =0.1.5 (Axum + Tokio)"]
    APP --> MIG["framework/database/migrations (compiled in)"]
    APP --> SEED["framework/database/seeders (reads shared/seed/demo-posts.json)"]
    LR --> DB[("SQLite or MariaDB via DATABASE_URL")]
    APP --> ROUTES["routes: GET / placeholder, GET /up"]
```

## 3. Technical Decisions

| Decision | Chosen Approach | Alternative Considered | Trade-off |
|---|---|---|---|
| Who owns the Laravel Rust `Application` | `october_rs::framework::application()` builds it; the CLI's `main` only calls it and `.run()` | Build the app in the CLI crate | Keeps the CLI free of framework types; library tests can build the same app |
| Command set | The binary is a Laravel Rust application: no arguments or `serve` starts HTTP; framework commands `migrate`, `db:seed`, `key:generate` come for free | Own clap CLI wrapping the framework | No duplicated command parsing; `compat:check` etc. arrive later as `#[command]`s |
| Configuration names | Framework variables plus `OCTOBER_RS_THEME` only (ADR 0021) | `OCTOBER_RS_*` for everything | Familiar to Laravel users; scripts map the conveniences |
| Startup checks | Run only for `serve`, before the server binds (migrate, db:seed and key:generate skip them): theme folder exists and is a directory; database reachable/creatable; port free (bind attempt) | Let the framework fail | Exact PRD messages and exit code 1 instead of framework panics or generic errors |
| Seed definition | JSON file `shared/seed/demo-posts.json` embedded at compile time (`include_str!`) and also read by the PHP edition's seed job | Hard-coded Rust array | One source for both editions (ADR 0019) |
| Seed idempotency | `db:seed` deletes all `demo_posts` rows and inserts the 25 again inside a transaction; `demo_messages` is emptied | Insert-if-missing | `init.sh` seeds on every start without doubling rows; deterministic ids |
| Dates | Stored as UTC `datetime` (`timestamp` on MariaDB) with second precision | Unix integers | Readable in both databases; the twin plugin reads the same values |
| Placeholder `GET /` | `text/plain; charset=utf-8` body `October RS is running` | 404 until F05 | `init.sh` readiness check and F12 probes work from day one |
| Health route | Laravel Rust's `.health("/up")` | Custom handler | Framework-native; F12 probes use it |
| Dependency policy | `cargo deny` with the permissive license allow-list in `rust/deny.toml` (only licenses actually present: MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2/3-Clause, ISC, Unicode-3.0, Zlib, CDLA-Permissive-2.0); yanked crates deny; unknown registries and git sources deny; our unpublished crates ignored | `cargo audit` only | One gate for licenses and advisories; audit stays available |

### Assumptions (decisions taken without an interview; review and override if needed)

- **Quality gates** are exactly `./scripts/gates.sh` (fmt, clippy `-D warnings`, test, deny), as listed in
  `docs/context/conventions.md`.
- **Fixture path convention:** `tests/fixtures/` at the repository root (from `october-parity` skill);
  F01 needs none.
- **Seeding convention:** Laravel Rust seeders (`database/seeders`, `#[seeder(default)]`) driven by the
  shared JSON file.
- **Test configuration:** tests set environment variables explicitly per test; there is no `.env.test`.
  `.env` at the repository root is for local runs only.
- **MariaDB for local verification** comes from Docker Compose (`compose.yaml`, MariaDB 11.8, database
  `october_rs_test`, ADR 0022); F12 later provides the cluster instance.
- **Migrations and seeders live under `src/framework/database/`**, so every use of Laravel Rust stays
  inside `src/framework/` (ADR 0003); seeders are registered with `with_seeders(discover(...))` because
  they live in the library crate.
- **Integration tests** read the database with `sqlx` (already in Laravel Rust's tree) so they never
  name Laravel Rust themselves.
- **Laravel Rust APIs** used here were checked against the 0.1.5 sources and bundled guides
  (ADR 0021): `Application::configure`, `with_routing`, `route.fallback`, `.health`, migrations,
  seeders, console commands. Any API that turns out different is fixed inside `framework` only.
- **`APP_KEY`:** `init.sh` runs `october-rs key:generate` when `APP_KEY` is unset; the command writes it
  to `.env` and refuses to overwrite an existing key.

## 4. Component Overview

**Workspace and policy:**

| File Path | New/Modified | Purpose | Key Responsibilities |
|---|---|---|---|
| `rust/Cargo.toml` | New | Workspace | members, `resolver = "3"`, `[workspace.lints]` (`unsafe_code = "forbid"`, clippy `unwrap_used`/`expect_used` warn outside tests), release profile (`lto = "thin"`, `codegen-units = 1`) |
| `rust/deny.toml` | New | Supply-chain policy | license allow-list, advisories, banned sources |
| `rust/crates/october-rs/Cargo.toml` | New | Library manifest | `laravel-rust = { version = "=0.1.5", default-features = false, features = ["database-sqlite", "database-mysql"] }`, `minijinja = "3"`, `thiserror`, `serde`, `serde_json`, `tracing` |
| `rust/crates/october-rs-cli/Cargo.toml` | New | Binary manifest | `[[bin]] name = "october-rs"`, depends on `october-rs`, `anyhow` |

**Library (`rust/crates/october-rs/src/`):**

| File Path | New/Modified | Purpose | Key Responsibilities |
|---|---|---|---|
| `lib.rs` | New | Crate root | declares modules; crate docs link to ADRs |
| `config.rs` | New | October RS configuration | reads `OCTOBER_RS_THEME` (default `themes/demo`), resolves it against the working directory, exposes `Config { theme_path }`; no Laravel Rust types |
| `startup.rs` | New | Pre-flight checks | theme folder check, port-free check, database-open check; returns typed `StartupError` with the PRD messages |
| `framework/mod.rs` | New | Only Laravel Rust boundary | re-exports October RS-facing types; nothing else in the crate names `laravel::` |
| `framework/application.rs` | New | App builder | `application() -> Application` with routing, migrations, seeders, startup checks hooked before serve |
| `framework/routes.rs` | New | HTTP routes | `GET /` placeholder, `.health("/up")`; F04 later replaces `/` with `route.fallback` |
| `framework/db.rs` | New | Database handle | `Db` wrapper exposing the queries later features need (none yet beyond seeding) |
| `theme/mod.rs`, `template/mod.rs`, `routing/mod.rs`, `component/mod.rs`, `ajax/mod.rs`, `compat/mod.rs` | New | Placeholders | doc comment naming the owning feature (F02, F03, F04, F07, F08, F09) |
| `framework/database/migrations/2026_12_03_000001_create_demo_posts_table.rs` | New | Migration | `demo_posts` table and indexes |
| `framework/database/migrations/2026_12_03_000002_create_demo_messages_table.rs` | New | Migration | `demo_messages` table |
| `framework/database/seeders/mod.rs` | New | Default seeder (discovered with `with_seeders`) | idempotent reset + insert of the 25 posts from the embedded JSON |

**Binary (`rust/crates/october-rs-cli/src/`):**

| File Path | New/Modified | Purpose | Key Responsibilities |
|---|---|---|---|
| `main.rs` | New | Entry point | `october_rs::framework::application().run()`; maps startup errors to exit code 1 and the message on stderr |

**Other:**

| File Path | New/Modified | Purpose | Key Responsibilities |
|---|---|---|---|
| `shared/seed/demo-posts.json` | New | Seed data | 25 posts (see Data Model) |
| `themes/demo/README.md` | New | Placeholder | says the theme arrives with F10 |
| `rust/README.md` | Modified | Docs | build, run, gates, pinning procedure for Laravel Rust upgrades |

## 5. Interfaces and Error Handling

**HTTP**

| Method | Path | Response |
|---|---|---|
| GET | `/` | `200`, `content-type: text/plain; charset=utf-8`, body `October RS is running` (until F05) |
| GET | `/up` | `200` from the framework health route |
| any | other | `404` (framework default until F04 adds the page router as fallback) |

**Binary**

| Invocation | Behavior |
|---|---|
| `october-rs` or `october-rs serve` | startup checks, then HTTP on `SERVER_HOST:SERVER_PORT`; logs one line each: configuration (no secrets), listening address |
| `october-rs migrate --force` | runs pending migrations on `DATABASE_URL`; logs each migration (`--force` skips the production confirmation) |
| `october-rs db:seed --force` | resets and inserts the demo data (`--force` skips the production confirmation) |
| `october-rs key:generate` | framework command; writes `APP_KEY` to `.env` |

**Startup errors (exit code 1, message on stderr, nothing served):**

| Condition | Message |
|---|---|
| Theme folder missing or not a directory | `theme folder not found: <path> (set OCTOBER_RS_THEME)` |
| Port in use | `port <port> is already in use; set OCTOBER_RS_PORT or stop the other process` |
| Database cannot be opened or created | `cannot open database at <url without credentials>: <reason>` |

Credentials in `DATABASE_URL` are never printed (user and password replaced by `***`).

**Build-time:** a `Cargo.lock` that resolves `laravel-rust` to anything other than the pinned version
fails the build because the requirement is `=0.1.5`; `rust/README.md` documents the upgrade procedure
(change the pin, re-read ADR 0021 facts, run gates).

## 6. Data Model

**Table: `demo_posts`**

| Column | Type (SQLite / MariaDB) | Nullable | Default | Description |
|---|---|---|---|---|
| `id` | integer primary key / `bigint unsigned auto_increment` | No | auto | Post id (1–25 after seed) |
| `title` | `varchar(200)` | No | – | Title |
| `slug` | `varchar(200)` | No | – | URL slug, unique |
| `excerpt` | `varchar(500)` | No | – | Short summary |
| `content_html` | `text` | No | – | Body HTML |
| `published_at` | `datetime` / `datetime` (UTC) | No | – | Publication time |

**Indexes:** `demo_posts_slug_unique` (unique, `slug`); `demo_posts_published_at_id_index` (`published_at`, `id`).

**Table: `demo_messages`**

| Column | Type (SQLite / MariaDB) | Nullable | Default | Description |
|---|---|---|---|---|
| `id` | integer primary key / `bigint unsigned auto_increment` | No | auto | Message id |
| `name` | `varchar(100)` | No | – | Sender name |
| `email` | `varchar(254)` | No | – | Sender email |
| `message` | `varchar(2000)` | No | – | Message body |
| `created_at` | `datetime` (UTC) | No | current time | Creation time |

MariaDB tables use `utf8mb4` / `utf8mb4_unicode_ci`.

**Seed (`shared/seed/demo-posts.json`):** an array of 25 objects `{ id, title, slug, excerpt,
content_html, published_at }`; `id` 1–25, `slug` `demo-post-01` … `demo-post-25`, `title`
`Demo post 01` … `Demo post 25`, `published_at` `2026-01-01T09:00:00Z` plus (id − 1) days, `excerpt`
and `content_html` deterministic text with the post number. Newest first therefore means id 25 first.

## 7. Testing Strategy

| Test File | Test Type | Target |
|---|---|---|
| `rust/crates/october-rs/src/config.rs` (unit) | Unit | theme path resolution, defaults |
| `rust/crates/october-rs/src/startup.rs` (unit) | Unit | each startup error and its message |
| `rust/crates/october-rs-cli/tests/cli.rs` (HTTP part) | Integration (spawns the binary) | `/` placeholder, `/up`, 404 |
| `rust/crates/october-rs-cli/tests/cli.rs` (database part) | Integration (SQLite in a temp dir; MariaDB when `TEST_MARIADB_URL` is set) | migrate + seed counts, ordering, idempotency, SQLite = MariaDB rows |
| `rust/crates/october-rs/tests/architecture.rs` | Integration | no `laravel::` outside `src/framework/`; exact `=` pin in the manifest |
| `rust/crates/october-rs-cli/tests/cli.rs` | Integration (spawns the binary) | missing theme, port in use, unwritable database, custom port |

| Test Function | Description | Assertions |
|---|---|---|
| `config_defaults_to_themes_demo` | no env | `theme_path` ends with `themes/demo` |
| `missing_theme_error_message` | nonexistent folder | message equals the PRD text with the path |
| `port_in_use_error_message` | listener bound first | message names the port |
| `database_url_credentials_redacted` | URL with user and password | message contains `***`, not the password |
| `home_returns_placeholder` | GET / | 200, text/plain, exact body |
| `health_returns_ok` | GET /up | 200 |
| `seed_inserts_25_posts` | migrate + seed | 25 posts, 0 messages |
| `seed_is_idempotent` | seed twice | still 25 posts, same ids |
| `posts_order_newest_first` | query by `published_at desc, id desc` | first slug `demo-post-25` |
| `laravel_only_in_framework` | scan `src/` | matches only under `src/framework/` |
| `laravel_rust_pinned_exactly` | read manifest | requirement starts with `=` |
| `cli_missing_theme_exits_1` | spawn with bad theme | exit 1, stderr message |
| `cli_port_in_use_exits_1` | spawn with taken port | exit 1, stderr names the port |
| `cli_custom_port` | `SERVER_PORT=8090` | GET / on 8090 returns 200 |
