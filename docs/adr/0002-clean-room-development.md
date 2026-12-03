# 0002 — Build from October's public docs and observed behavior only

- Status: Accepted
- Date: 2026-12-03
- Deciders: project owner, architect, pm-october

## Context

October CMS is source-available under an End User License Agreement, not open source. A license is
required to run it in production, and the EULA limits what may be done with the product. October RS
reimplements October's behavior, and the proposal to the October team depends on the project being
safe for them to adopt. A reimplementation guided by reading October's PHP source could be treated as
a derivative work.

## Decision

Until a written agreement with the October team says otherwise:

1. **Allowed sources:** October's public documentation, October's public announcements, and behavior
   observed by running a licensed local October v4 install (rendered HTML, HTTP headers, AJAX JSON).
2. **Forbidden:** copying, pasting, translating or paraphrasing October CMS source code (PHP, JavaScript,
   CSS, templates) into this repository; reading October source to decide how to implement a feature.
3. **Provenance:** every behavior in `docs/product/parity/` carries its source: a documentation URL,
   `OBSERVED (October vX.Y.Z)` with the fixture path, or `UNVERIFIED`. UNVERIFIED cases cannot become
   contract items.
4. **Test material:** the official October demo theme and anything captured from it stay in the
   git-ignored `themes/october-demo/` and `private/` folders.
5. **Third-party libraries** with their own licenses (for example the Larajax client, ADR 0010) are
   used only under that license, recorded in `rust/deny.toml` or `THIRD_PARTY.md`.
6. **Doubt stops work:** an agent unsure whether something counts asks the project owner first.

## Alternatives

- Ask the October team for source access first: right long term, but blocks the PoC on a conversation
  that the PoC is meant to start.
- Use October's source as reference and clean up later: cheap now, and could poison the whole
  proposal if questioned.

## Consequences

- Some behaviors take longer to pin down, because they need a capture rather than a code read.
- The parity specs become a useful artifact in their own right: a documented behavior spec of October.
- Reviewers can audit provenance case by case.

## Deferred

The long-term license and repository home of October RS, which the October team decides.
