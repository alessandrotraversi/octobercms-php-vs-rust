# 0016 — Repository layout: `php/` and `rust/` side by side

- Status: Accepted
- Date: 2026-12-03
- Deciders: project owner, architect

## Context

The PoC compares two editions of the same CMS: October CMS v4 in PHP (the reference used for fixtures
and the benchmark) and October RS in Rust. The project owner asked for both to live in this
repository, each in its own folder. October CMS itself is licensed software under an EULA and must
never be committed (ADR 0002); our own PHP twin plugin (ADR 0013) is ours and must be committed.

## Decision

```
php/                          PHP edition
  README.md                   install and run the reference October v4 (committed)
  october/                    October CMS v4 install (git-ignored; OCTOBER_V4_PATH)
  plugins/octoberrs/demo/     our twin plugin OctoberRs.Demo (committed), symlinked into
                              php/october/plugins/octoberrs/demo
rust/                         Rust edition
  Cargo.toml                  workspace root
  deny.toml  Cargo.lock          (toolchain versions: root mise.toml, ADR 0017)
  crates/october-rs/          library
  crates/october-rs-cli/      binary `october-rs`
themes/demo/                  shared: the same theme runs on both editions (symlinked into php/october/themes/)
shared/component-markup/      shared: default component markup copied into both editions (ADR 0013)
tests/fixtures/  benchmarks/  docs/  scripts/  storage/  mise.toml   shared, at the root
```

- Everything both editions use (theme, fixtures, benchmark, SQLite data, docs, scripts) stays at the
  root, so neither edition owns the comparison.
- Cargo commands run in `rust/` or with `--manifest-path rust/Cargo.toml`; `scripts/gates.sh` runs the
  quality gates there. `scripts/init.sh` builds and serves the Rust edition; `scripts/v4.sh` serves the
  PHP edition for captures.
- `.gitignore` ignores `php/october/`. `OCTOBER_V4_PATH` in `.env` points to it.

## Alternatives

- October v4 outside the repository (the earlier plan): keeps licensed code far from git, but the
  project owner wants both editions visible side by side; the `.gitignore` rule gives the same safety.
- Cargo workspace at the root: plain `cargo` commands work everywhere, but the two editions would no
  longer be symmetrical.

## Consequences

- Paths in docs and skills use `rust/crates/...`. The `october-rs-arch` skill must be updated from a
  local session (`.claude/` cannot be written remotely); the updated text is staged in
  `docs/adr/skill-updates/october-rs-arch.SKILL.md`.
- Claude Code's allowed `cargo fmt/clippy/test` commands still match with `--manifest-path`;
  `scripts/gates.sh` and `scripts/v4.sh` should be added to `.claude/settings.json` permissions.

## Deferred

Nothing.
