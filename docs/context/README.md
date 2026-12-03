# Project context

Project-specific knowledge consumed by the FDD skills (`.claude/skills/`) and the agents
(`.claude/agents/`). The FDD skills stay generic; this folder makes them October RS.
Write in English, be concrete (names, numbers, formats, env var names), never paste secrets.

| File | Read by | Holds |
|---|---|---|
| `product.md` | prd-writer, pm-october | the PoC question, audience, in/out scope and why, deliverables |
| `domain.md` | prd-writer, spec-writer, laravel-specialist | October CMS glossary and behavior rules |
| `stack.md` | spec-writer, implement-feature, architect, rust-specialist | Rust, Laravel Rust, MiniJinja, SQLite, pinned versions |
| `conventions.md` | spec-writer, implement-feature, fix-runner | layout, errors, tests, quality gates, git |
| `integrations.md` | spec-writer, implement-feature | October v4 reference instance; no external services |
| `environments.md` | evaluator, fix-runner, qa-engineer | bring-up / tear-down, ports, fixtures, benchmark machine |

Precedence on conflict: `contract.md` > `spec.md` > ADRs in `docs/adr/` > `docs/context/` >
patterns inferred from code > stack defaults.
Delete sections that do not apply; an empty heading is worse than no heading.
