# Working guidelines

How we work on October RS, for people and agents alike. Rules that are already written elsewhere are
linked, not repeated: ground rules in `AGENTS.md`, code rules in the `october-rs-arch` skill,
conventions in `docs/context/conventions.md`, parity method in the `october-parity` skill, the pipeline
in `docs/guides/fdd.md`.

## 1. Principles

1. **Answer the question.** Every piece of work must bring us closer to "does an October theme run on
   Laravel Rust unchanged?". If it does not, it waits (PRD Section 7).
2. **Evidence over claims.** A behavior is real when a test shows it. A number is real when the command
   that produced it is committed. Write "not verified" rather than guess.
3. **Report, never drop.** Anything in a theme that October RS cannot handle produces a diagnostic with
   file and line. Silent omission is a bug.
4. **Small, reversible steps.** One feature branch per feature, one commit per phase, ADRs before
   expensive decisions.
5. **Clean room.** Public docs and observed output only (ADR 0002). When unsure, stop and ask.

## 2. Sources of truth

| Question | Source |
| --- | --- |
| What are we building and why? | `docs/PRD.md`, `docs/context/product.md` |
| What is the status of feature F07? | `docs/prd_progress.json` (written only by the FDD skills) |
| How must October behave here? | `docs/product/parity/<topic>.md` and `tests/fixtures/` |
| Why is the code shaped this way? | `docs/adr/` and `docs/design-doc.md` |
| What exactly must F07 do to pass? | `docs/F07-<slug>/contract.md` |
| How do I build, run, test? | `docs/context/environments.md`, `scripts/` |

On conflict: `contract.md` > `spec.md` > ADRs > `docs/context/` > code.

## 3. Who does what

| Step | Lead | Reviews |
| --- | --- | --- |
| Scope, stories, acceptance criteria, October team messages | pm-october | architect |
| Parity specs and fixtures | laravel-specialist | qa-engineer |
| ADRs, design doc, module boundaries | architect | rust-specialist, security-specialist |
| Specs and contracts (`spec-writer`) | architect | qa-engineer; security-specialist for loader, templates, AJAX; staff-designer for UI |
| Implementation and fixes | rust-specialist | architect (boundaries), security-specialist (sensitive paths) |
| Evaluation and definition of done | qa-engineer + `evaluator` skill | — |
| Demo theme, design notes, results page | staff-designer | design-critic |

Hand-offs are files, not chat: a reviewer's findings go into the artifact under review or into
`docs/qa/`, `docs/security/findings/`, `docs/design/`.

## 4. Definition of done (any feature)

- [ ] Every item in the feature's `contract.md` passes in the latest eval report.
- [ ] Quality gates pass: `./scripts/gates.sh` (fmt, clippy, test, deny, run in `rust/`).
- [ ] Behavior that imitates October has a parity case with a source and, where possible, a fixture.
- [ ] New theme-facing errors name file and line; production responses leak no internals.
- [ ] Docs touched by the change are updated in the same branch (context, ADR, threat model).
- [ ] `docs/prd_progress.json` shows `done`, written by the pipeline.

## 5. Theme compatibility

- Accept October's format as it is. Never require a theme author to rename, move or edit a file.
- When something cannot be supported, decide which of the three statuses applies and say so in the
  diagnostic: `supported`, `supported-with-rewrite`, `unsupported`.
- Diagnostic reasons are written for a PHP developer: what was found, why it does not run on October RS,
  what to do instead. No Rust jargon.
- Never add a construct to the translator without a parity case and a fixture.

## 6. Writing

- English for code, commits, ADRs, specs and anything the October team may read; Brazilian Portuguese
  with the project owner in conversation.
- Lead with the point. Short sentences. Numbers with units. Names of files, functions and commands in
  backticks.
- Do not describe October behavior from memory; link the doc page or the fixture.

## 7. Security habits

- Treat every theme as untrusted input, including our own when tests generate it.
- Any new raw-output path, file access or handler entry point is reviewed by the security-specialist
  and listed in the threat model.
- No secrets, license keys or October demo theme material in the repository. `.env` stays local.
- Test only against local instances. Never probe octobercms.com, laravel.com or any third-party host.

## 8. Benchmarks and public numbers

- Follow ADR 0018 (local k3d cluster, 1, 2 and 3 pods, one edition at a time, identical pod budgets).
  No number leaves the repository without its machine and cluster record and commands.
- Laravel's 18x figure is quoted as Laravel's, with the link, never as ours.
- Results are offered to the October team for review before any public use.

## 9. Communication with the October team

- The repository and all results stay private until the October team answers the proposal.
- The pm-october drafts every message to them; the project owner sends it.
- Promise only what a passing contract or an accepted ADR supports.

## 10. Keeping the skills in step with the ADRs

`.claude/` is edited only from a local session (Claude Code or Kiro on this machine); remote tools
cannot write there. When an ADR changes a rule in `.claude/skills/october-rs-arch/SKILL.md` or
`.claude/skills/october-parity/SKILL.md`, the architect updates the skill in the same commit as the
ADR. A reviewer who finds an ADR and a skill disagreeing treats the newest accepted ADR as right and
opens the fix.
