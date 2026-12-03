# Stack

| Area | Choice | Notes |
| --- | --- | --- |
| Versions | mise (`mise.toml` at the root) | Every language version comes from mise (ADR 0017): Rust 1.99 + clippy/rustfmt, PHP 8.4, Node 22, cargo-deny, cargo-audit, oha. Never Homebrew/rustup/nvm for languages. |
| Language | Rust, edition 2024, toolchain ≥ 1.99 | Workspace in `rust/` (ADR 0016); version pinned in `mise.toml`. |
| Framework | Laravel Rust (`laravel-rust`), beta 0.x | Pin exactly (`=0.x.y`). Only `rust/crates/october-rs/src/framework/` imports it. Docs: https://laravel.com/rust/docs · https://docs.rs/laravel-rust |
| HTTP runtime | Axum + Tokio (through Laravel Rust) | Do not depend on Axum directly unless an ADR says so. |
| Templates | MiniJinja | No custom tags: October tags are rewritten before rendering (template ADR). Autoescape on. |
| INI parsing | decided in the theme-loader ADR | Must report line numbers. |
| Database | SQLite natively, MariaDB in the cluster (blog components, contact form, sessions) | Migrations and seed for the demo data; the same database file is used by the October v4 benchmark run. |
| Errors | `thiserror` in libraries, `anyhow` in the CLI | See `october-rs-arch` skill. |
| Tests | `cargo test`, `proptest`, golden-output fixtures | No network in tests. |
| Supply chain | `cargo deny`, `cargo audit` | Pinned versions; every new crate reviewed. |
| Benchmark | `oha` as a Kubernetes Job | Matrix and fairness rules in ADR 0018; exact commands in `benchmarks/README.md`. |
| Local cluster | k3d (k3s in Docker), Traefik, metrics-server, local-path; Kustomize; Docker engine on the Mac | Same pattern as `alessandrotraversi/devops-app-api` (ADR 0018). k3d, kubectl, helm from mise. |
| Local services | Docker Compose (`compose.yaml`): MariaDB 11.8 today; caches or queues only when a feature needs them | ADR 0022. `mise run services:up` / `services:down`. |
| Cluster database | MariaDB (StatefulSet) | Native development keeps SQLite; October RS selects the driver from Laravel Rust's `DATABASE_URL` (ADR 0019). |
| E2E | Playwright (Node from mise) + HTTP checks | `tests/e2e/`, run in the cluster only. |
| Reference system | October CMS v4 (PHP 8.4 and Composer via mise), in `php/october/` | For fixtures and benchmark comparison; git-ignored, never committed. |

## Approved / forbidden

- Approved without discussion: `thiserror`, `anyhow`, `serde`, `minijinja`, `tracing`, `proptest`,
  `insta` (snapshots of our own output only, never as a substitute for October fixtures).
- Needs an ADR: any second template engine, any direct Axum/hyper usage outside `framework`, any C
  dependency, any async runtime other than Tokio.
- Forbidden: copying or porting October CMS PHP source; unpinned git dependencies.

## Laravel Rust caveat

The framework shipped its first public beta on 1 December 2026. APIs described in agent prompts may
already be out of date. Before using any API, read the docs or crate source (the `context7` MCP can
fetch them) and cite it in the spec's Assumptions.
