# 0017 — Language and tool versions are managed with mise

- Status: Accepted
- Date: 2026-12-03
- Deciders: project owner

## Context

The repository holds two editions (ADR 0016): Rust (Laravel Rust needs Rust 1.99 or later) and PHP
(October CMS v4 needs PHP 8.2 or later, plus Composer). Node runs the MCP servers. Agents run commands
in non-interactive shells, where a version installed some other way (Homebrew, rustup defaults, system
PHP) can silently differ from what the project expects. The project owner requires mise for every
language version.

## Decision

1. **`mise.toml` at the repository root is the single source of versions**: `rust` (with `clippy` and
   `rustfmt`), `php`, `node`, and the Cargo tools `cargo-deny`, `cargo-audit`, `oha`. Exact pins live
   there; no `rust-toolchain.toml`, `.nvmrc` or `.php-version` files.
2. **Never install or switch a language version another way** (no `brew install php`, `rustup default`,
   `nvm use`). Tools that are not languages and that mise does not cover (nginx for the benchmark, `gh`,
   `tmux`) may come from Homebrew.
3. **Non-interactive shells:** scripts call language tools through `mise exec --` when mise is present.
   On the project owner's Mac, mise shims are on `PATH` (`eval "$(mise activate zsh --shims)"` in
   `~/.zprofile`), so plain `cargo`, `php` and `composer` in agent sessions resolve to the pinned versions.
4. **Tasks:** `mise run gates|init|stop|v4` wrap the scripts in `scripts/`; the scripts remain the
   interface the FDD skills use.
5. **PHP:** installed with mise's registry `php` tool, which builds from source and installs Composer
   alongside it. If the build fails on macOS, the fix is installing the build dependencies it names,
   not switching to Homebrew PHP.
6. Changing a pin is a commit to `mise.toml` with the reason in the message.

## Alternatives

- `rust-toolchain.toml` plus Homebrew PHP: works, but two mechanisms and unpinned PHP.
- Docker for PHP: pins everything, but adds virtualization to the benchmark machine (ADR 0014).

## Consequences

- One command (`mise install`) prepares a machine; versions are visible in one file.
- Building PHP from source takes several minutes the first time.

## Deferred

`mise.lock` for exact tool versions, once the lockfile feature is stable in the installed mise.
