# Architecture decision records

One file per decision: `NNNN-kebab-title.md` with Status, Context, Decision, Alternatives,
Consequences, Deferred. The architect owns this folder. An accepted ADR changes only through a new ADR
that supersedes it. When an ADR changes a rule in `.claude/skills/october-rs-arch/SKILL.md`, update the
skill in the same commit.

| # | Decision | Status |
| --- | --- | --- |
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-clean-room-development.md) | Build from October's public docs and observed behavior only | Accepted |
| [0003](0003-workspace-and-framework-isolation.md) | Two-crate workspace; Laravel Rust only behind `framework` | Accepted |
| [0004](0004-theme-file-parsing.md) | Hand-written, line-aware parser for `.htm` sections and INI | Accepted |
| [0005](0005-theme-loading-and-live-reload.md) | Runtime theme loading, cache by path and mtime | Accepted |
| [0006](0006-twig-to-minijinja-translation.md) | Line-preserving source translation of October Twig to MiniJinja | Accepted |
| [0007](0007-page-routing.md) | October RS router behind one catch-all framework route | Accepted |
| [0008](0008-render-pipeline.md) | Render page first, then layout, with a per-render context | Accepted |
| [0009](0009-component-model.md) | `Component` trait, static registry, overridable default markup | Accepted |
| [0010](0010-ajax-framework.md) | October AJAX protocol from captures; MIT Larajax client, vendored | Accepted |
| [0011](0011-php-code-sections.md) | PHP code sections are recorded, never executed | Accepted |
| [0012](0012-compat-check.md) | `compat:check` is read-only and reuses loader and translator | Accepted |
| [0013](0013-october-v4-reference-twin.md) | Our own October v4 plugin mirrors the demo components | Accepted |
| [0014](0014-benchmark-setup.md) | Benchmark fairness rules (native macOS) | Superseded by 0018 |
| [0015](0015-plugin-model.md) | Plugins after the PoC: compiled crates plus a WASM tier | Proposed |
| [0016](0016-repository-layout-php-and-rust.md) | Repository layout: `php/` and `rust/` side by side | Accepted |
| [0017](0017-toolchain-versions-with-mise.md) | Language and tool versions are managed with mise | Accepted |
| [0018](0018-benchmark-and-e2e-on-local-k3d.md) | Benchmark and E2E on local k3d with 1, 2 and 3 pods | Accepted |
| [0019](0019-mariadb-in-cluster.md) | MariaDB in the cluster, SQLite for native development | Accepted |
| [0020](0020-shared-state-across-replicas.md) | Sessions, CSRF and flash work across replicas | Accepted |
| [0021](0021-configuration-and-framework-facts.md) | Configuration uses Laravel Rust's variables; facts checked in 0.1.5 | Accepted |
| [0022](0022-local-services-with-docker-compose.md) | Local services (MariaDB, future cache) with Docker Compose | Accepted |
| [0023](0023-october-v4-on-laravel-octane.md) | October v4 on Laravel Octane as a second PHP setup in the benchmark | Accepted |
