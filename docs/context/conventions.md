# Conventions

## Code

- Architecture and module rules: `.claude/skills/october-rs-arch/SKILL.md`.
- Small modules with one reason to change; early returns over nesting.
- Error messages name the offending value, the expected shape and, for theme input, file and line.
- Comments explain why, not what. Code, comments and identifiers in English.
- Logs: `tracing` with structured fields; CLI output is plain text.

## Quality gates

These commands are the contract's Quality gates and must pass before any stage reports success.
The Cargo workspace lives in `rust/` (ADR 0016); `./scripts/gates.sh` runs all of them there:

```bash
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace
cargo deny --manifest-path rust/Cargo.toml check     # once rust/deny.toml exists
```

## Tests

- Every new public function gets a test; every bug fix gets a regression test.
- Parity tests compare with `tests/fixtures/` captures (see `october-parity` skill); allowed
  normalizations are listed only in `docs/qa/test-plan.md`.
- Fakes are named types, not inline stubs. No network in tests.

## Documents

- ADRs: `docs/adr/NNNN-kebab-title.md` (Status, Context, Decision, Alternatives, Consequences, Deferred).
- Feature artifacts: `docs/F<ID>-<slug>/` written by the FDD skills; never edited by hand to make an
  item pass.
- Parity specs: `docs/product/parity/`; security findings: `docs/security/findings/`.

## Git

- Conventional Commits (`feat(F03): …`, `fix(F03): cycle 2 — …`, `docs(adr): …`).
- One branch per feature: `feat/F<ID>-<slug>`. PRs only from feature branches.
- Never `--no-verify`. Never commit `.env`, license keys, the official October demo theme or its output.
- The repository is public as a research project, with the October team's agreement. The README keeps
  the "not affiliated with or endorsed by October CMS" note near the top.
