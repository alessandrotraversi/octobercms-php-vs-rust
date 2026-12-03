---
name: october-rs-arch
description: Architecture and code rules for October RS Rust crates. Load before writing, planning or reviewing any Rust code in crates/ — including inside implement-feature, fix-runner and spec-writer runs — and whenever a change touches the Laravel Rust framework, MiniJinja, the theme loader, routing, components or AJAX handlers.
---

# October RS architecture rules

These rules hold until an ADR in `docs/adr/` changes them; the architect agent owns this file.
When an ADR and this file disagree, the newest accepted ADR wins and this file must be updated.

## Workspace

The Cargo workspace lives in `rust/`; the PHP reference edition lives in `php/` (ADR 0016).

```
rust/crates/october-rs/     library: everything a site needs at runtime
  src/theme/                theme loader: .htm parsing (INI settings / code / markup split by ==),
                            layouts, pages, partials, content; runtime reload without rebuild
  src/template/             October Twig → MiniJinja translation, filters (|page |theme |media),
                            source maps back to theme file + line
  src/routing/              page `url` patterns (/blog/:slug, optional and regex params) → routes
  src/component/            Component trait, registry, properties from the page INI section
  src/ajax/                 October AJAX wire protocol: handler dispatch, partial updates, flash
  src/compat/               compat:check analysis (pure; reads files, never executes them)
  src/framework/            THE ONLY module that imports `laravel` (Laravel Rust) types
rust/crates/october-rs-cli/ binary: `serve`, `compat:check`, other commands
themes/demo/                our own October-format test theme
tests/fixtures/             reference output captured from October v4 (see october-parity skill)
```

Module names above are the target; follow the code if an ADR has already renamed them.

## Dependency direction

```
october-rs-cli ─► framework ─► { routing, ajax } ─► { template, component } ─► theme
                     │                                                    compat ─► theme
                     └─► laravel-rust (pinned =0.x.y)
```

- `theme`, `template`, `compat` are pure: no network, no global state, no Laravel Rust types. They take
  paths/strings and return values or typed errors, so they are unit-testable without a server.
- Only `framework` touches Laravel Rust. Everything else talks to it through October RS traits/types.
  If you need a Laravel Rust type elsewhere, add a small wrapper in `framework` instead.
- `component` and `ajax` handlers receive an October RS request context, never an Axum or Laravel Rust
  request directly.

## Errors

- Library crates use `thiserror` enums per module; `anyhow` only in `october-rs-cli`.
- Errors from theme input carry `theme_path` and `line` (and column when known), and name the offending
  value and the expected shape: `partial "blog/card" not found in themes/demo/partials (from pages/blog.htm:14)`.
- No `unwrap()`, `expect()` or `panic!` outside tests and startup configuration. No `unsafe`.
- Production responses never include file system paths or stack traces; debug builds may.

## Templates

- MiniJinja autoescape stays on for `.htm` output. Any raw-output path is explicit, named, and listed in
  `docs/security/threat-model.md`.
- October tags MiniJinja lacks (`{% partial %}`, `{% component %}`, `{% placeholder %}`, `{% put %}`,
  `{% framework %}`, `{% styles %}`, `{% scripts %}`, `{% flash %}`) are handled as decided in the
  template-translation ADR. Do not invent a second mechanism.
- Translation keeps a source map so a MiniJinja error points at the original theme file and line.

## Code sections

PHP code sections (`function onStart()`, `onInit`, `onEnd`, any `<?php` / `==` code block) are never
executed or translated. The loader records them, the page renders without them where possible, and
`compat:check` reports them as unsupported with file and line.

## Tests and gates

Run all of these before declaring work done; they are the contract's Quality gates:

```bash
./scripts/gates.sh      # runs the four commands below inside rust/ (ADR 0016)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check        # once rust/deny.toml exists
```

- Every new public function gets a test; every bug fix gets a regression test.
- Parsers and the translator get fixture tests over real theme files in `themes/demo/` and
  `tests/fixtures/`, plus property tests (`proptest`) for the INI/section splitter.
- Golden-output tests compare rendered HTML with October v4 captures; normalization rules live in
  `docs/qa/test-plan.md`, nowhere else.
- Fakes for I/O are named types (`InMemoryTheme`, `FakeClock`), not inline closures.

## Performance

- Parse and translate each theme file once; cache by path + mtime; invalidate on change.
- No blocking file I/O on Tokio worker threads in the request path (use `spawn_blocking` or a cache).
- Claims of speed come with the `oha` command and output; see `benchmarks/README.md`.

## Licensing

Implement from October's public documentation and from observed output only. Never copy, paste or
translate October CMS source code. If you are unsure whether something counts, stop and ask.
