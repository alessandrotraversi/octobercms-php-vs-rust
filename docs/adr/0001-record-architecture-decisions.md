# 0001 — Record architecture decisions

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, project owner

## Context

October RS is built by a human and a team of agents working through the FDD pipeline. Agents start
each session without memory of earlier ones, and the October team will review the repository later.
Both need to know why the code is shaped the way it is, not only how.

## Decision

Every decision that is expensive to reverse, crosses module boundaries, adds a dependency outside the
approved list in `docs/context/stack.md`, or changes a rule in the `october-rs-arch` skill gets an ADR
in `docs/adr/` before code is written.

- Format: Status, Context, Decision, Alternatives, Consequences, Deferred. Short sentences, concrete names.
- Statuses: Proposed, Accepted, Superseded by NNNN, Rejected.
- Numbering is sequential and never reused.
- Precedence (from `docs/context/README.md`): `contract.md` > `spec.md` > ADRs > `docs/context/` > code.
- Specs reference the ADRs they rely on in their Assumptions section.

## Alternatives

- Decisions only in specs: specs are per feature, so cross-cutting decisions would be repeated and drift.
- A single design document: good for the overview (we have `docs/design-doc.md`), poor at recording
  why one option beat another at a point in time.

## Consequences

- Reviewers (architect, security-specialist, the October team) have one place to challenge a decision.
- A small cost per decision; easy decisions stay out of ADRs.

## Deferred

Nothing.
