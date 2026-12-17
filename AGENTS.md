# AGENTS.md

> Loaded by every agent session (Claude Code reads it through the `CLAUDE.md` symlink; Kiro loads
> `AGENTS.md` alongside `.kiro/steering/`). Keep it short and stable: project knowledge lives in
> `docs/context/`, procedures in `.claude/skills/`. See `docs/guides/fdd.md`.

## Project

October RS (working name) reimplements October CMS on **Laravel Rust** (Laravel's official Rust
framework, first public beta 1 December 2026, MIT, built on Axum + Tokio). This repository is the
proof of concept, shown to the October CMS team and public as a research project since December
2026 (not affiliated with or endorsed by October CMS).

**The question the PoC answers:** can an October CMS theme run on Laravel Rust without its author
rewriting it?

- Scope (in/out and why): `docs/context/product.md`
- PRD: `docs/PRD.md` · Progress: `docs/prd_progress.json` (created by `prd-writer`)
- Project context (read before planning or implementing): `docs/context/`

## Ground rules (every agent, non-negotiable)

- **Licensing.** October CMS is source-available under an EULA, not open source. Do not copy, paste
  or translate October CMS source code into this repository. Work from the public documentation and
  observed behavior (rendered output, HTTP responses). In force until a written agreement with the
  October team says otherwise.
- **Test theme.** The repository ships its own theme in October's format (`themes/demo/`). The
  official October demo theme is used only for private testing and is never committed.
- **Public research repository** (the October team agreed, December 2026). Keep the "not affiliated
  with or endorsed by October CMS" note near the top of the README.
- **Laravel Rust is beta (0.x).** Pin exact versions. Only the `framework` module touches its APIs
  (load the `october-rs-arch` skill). Never guess an API: check its docs or crate source first.
  Requires Rust 1.99 or later.
- **Versions come from mise, always.** `mise.toml` pins Rust, PHP, Node and the Cargo tools (ADR 0017).
  Never install or switch a language version with Homebrew, rustup, nvm or system packages; to change a
  version, edit `mise.toml`. In scripts use `mise exec --`; interactive and agent shells use mise shims.
- **Benchmarks** always publish hardware, theme, database and exact commands. Laravel's own "18x"
  figure is quoted as Laravel's, never as ours.
- **Language.** Talk to the user in Brazilian Portuguese. Code, comments, commits, ADRs, specs,
  `docs/context/` and documents meant for the October team are in English.

## Layout

```
php/                      the PHP edition: reference October CMS v4 (php/october/, git-ignored, = OCTOBER_V4_PATH)
php/plugins/octoberrs/demo/  our October v4 twin plugin (ADR 0013), linked into php/october/plugins/
rust/                     the Rust edition: Cargo workspace (Cargo.toml, deny.toml)
mise.toml                 language and tool versions for both editions (ADR 0017)
rust/crates/october-rs/      core: theme loader, router, template translation, components, AJAX
rust/crates/october-rs-cli/  serve, compat:check and other commands
deploy/k8s/               Kustomize base + overlays for the local k3d cluster (ADR 0018)
scripts/k8s/              cluster, build, deploy, seed scripts for the cluster
tests/e2e/                E2E suite run in the cluster at 1, 2 and 3 pods
themes/demo/              our own October-format test theme
tests/fixtures/           reference output captured from October v4 (october-parity skill)
benchmarks/               scripts and results
docs/context/             project knowledge read by the FDD skills
docs/F<ID>-<slug>/        per-feature spec, plan, contract, eval reports (FDD)
docs/adr/ docs/product/ docs/qa/ docs/security/ docs/design/
```

## Environment

- `./scripts/init.sh` builds and starts the October RS server in the background (logs in `.pids/`).
- `./scripts/stop.sh` stops it; `./scripts/stop.sh --clean` also removes local SQLite data.
- **Local services (database, cache, …) come from Docker Compose** (`compose.yaml`, ADR 0022):
  `mise run services:up` / `services:down`. Never install them with Homebrew.
- `./scripts/v4.sh start|stop|status` runs the reference October v4 in `php/october/` (port `OCTOBER_V4_PORT`, default 8081) for fixture captures; install steps in `php/README.md`.
- Do not run the server some other way while evaluating; the FDD evaluator relies on these scripts.
- Secrets come from the environment or git-ignored `.env` files. Never hardcode keys.
- **Two test loops.** The FDD loop is native and fast (`init.sh`, SQLite). The E2E suite and the benchmark run
  only in the local k3d cluster with 1, 2 and 3 pods per edition and MariaDB (ADR 0018–0020):
  `mise run k8s:up`, `k8s:build`, `k8s:deploy <php|rust> <n>`, `e2e`, `bench`.
- **The October v4 image never leaves the local k3d registry** (`k3d-octoberbench-registry:5050`): it
  contains October's licensed code.

## Feature-Driven Development (FDD) workflow

Every feature goes through the same pipeline. Do not skip stages.

1. `prd-writer` → `docs/PRD.md` + `docs/prd_progress.json`
2. `spec-writer F<ID>` (or `wave <N>`) → `docs/F<ID>-<slug>/{spec,plan,contract}.md`
3. `implement-and-evaluate F<ID>` (one feature) or `/implement-and-evaluate-tmux wave <N>` (a wave)
   — internally `implement-feature` → `evaluator` → `fix-runner` → `evaluator` … → PR
4. `docs/prd_progress.json` is the single source of truth for feature status; only the skills write it.
5. `/fdd-status` shows the next step; `/fdd-context <text>` records new project knowledge.

## Rust work

- Before writing or reviewing Rust, load the `october-rs-arch` skill. When an ADR in `docs/adr/`
  changes one of its rules, update the skill in the same commit (architect owns it).
- Decisions already made: `docs/adr/` (index in `docs/adr/README.md`); overview in `docs/design-doc.md`;
  working rules in `docs/guides/guidelines.md`.
- Before anything that must match October behavior (parity specs, fixtures, golden tests), load the
  `october-parity` skill.
- Quality gates (must pass before work is declared done):
  `./scripts/gates.sh` (runs, from `rust/`: `cargo fmt --all -- --check` ·
  `cargo clippy --workspace --all-targets -- -D warnings` · `cargo test --workspace` · `cargo deny check`).
  From the repository root use `--manifest-path rust/Cargo.toml`. Layout: ADR 0016.

## Team (subagents in `.claude/agents/`)

| Agent | Use for |
| --- | --- |
| `pm-october` | Scope, PRD, priorities, acceptance criteria, October terminology, messages to the October team |
| `architect` | Module boundaries, ADRs, framework isolation, plugin model, spec and code reviews |
| `rust-specialist` | Idiomatic Rust, Laravel Rust APIs, MiniJinja, performance; implements features |
| `laravel-specialist` | How October CMS / Laravel PHP behave; parity specs and reference fixtures |
| `qa-engineer` | Contract review, golden-output tests, compat:check corpus, benchmark method, definition of done |
| `security-specialist` | Threat model, theme/template/AJAX security, supply chain |
| `staff-designer` | Demo theme, design notes, benchmark page, promo visuals |
| `platform-engineer` | Local k3d cluster, images, Kustomize manifests, E2E and benchmark runs (staged in `docs/adr/skill-updates/` until copied into `.claude/agents/`) |
| `design-critic` | Skeptical, read-only scoring of finished UI |

## Rules

- NEVER create scratch files in the repository root.
- NEVER bypass git hooks (`--no-verify`). If a gate is wrong, stop and ask.
- NEVER edit `contract.md` to make a failing item pass; fix the code or regenerate with `spec-writer`.
