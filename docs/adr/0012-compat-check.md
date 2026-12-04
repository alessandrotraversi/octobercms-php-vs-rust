# 0012 — `compat:check` is read-only and reuses loader and translator

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, pm-october, qa-engineer

## Context

`compat:check` tells a theme author what will not run before they try. If it used its own analysis,
it would drift from what the server actually does, and a green report could still produce a broken
page. It also runs on themes we do not trust, including the official demo theme kept privately.

## Decision

1. **Same code paths:** `compat` calls `theme` (parse), `template` (translate, collecting diagnostics),
   `routing` (conflicts) and the component registry's name list. It adds no rules of its own except
   aggregation; a finding exists only if the server would hit the same condition.
2. **Read-only:** no rendering, no database, no network, no execution of anything in the theme.
3. **Report schema** (shared with `tests/fixtures/compat/*/expected-report.json`):
   `{ "file", "line", "construct", "status", "reason" }`, status in `supported`,
   `supported-with-rewrite`, `unsupported`.
4. **Exit codes:** 0 no unsupported findings; 2 unsupported found (or any rewrite with `--strict`);
   1 the check could not run.
5. **Wording:** reasons are written for a PHP developer: what was found, why it cannot run, what to do.
   The pm-october reviews the reason strings.

## Alternatives

- A separate linter with its own grammar: faster to start, guaranteed to drift.
- Render every page with sample data: finds more, but executes untrusted input paths and needs a
  database; not for a static check.

## Consequences

- Every translator improvement improves `compat:check` for free, and every translator gap shows up
  in it.
- `compat:check` is the quickest way to estimate how far October RS is from real themes, which makes
  it a key part of the October team demo.

## Deferred

Checking `theme.yaml`, assets, and plugin dependencies declared by a theme.

## Amendments

- 2026-12-04 (F09): implemented as `october_rs::compat`. Sources: the theme scan (parse, encoding and
  size errors), code sections, translator diagnostics, `component::instantiate` (unknown components,
  invalid written values), and the route table (conflicts and invalid URLs, reported as `unsupported`
  because October's own precedence is not verified). Supported findings list routed pages, available
  components and content files. Unknown filters come from the translator, which checks every `|name`
  against `template::filters::KNOWN`; a render test proves each listed filter is registered, so the
  list cannot drift from what pages can use. Arrow functions (`=>`) are reported too. Twig's
  `replace` and `slice` are registered with Twig's meaning, and `keys`, `merge`, `nl2br`,
  `striptags`, `url_encode`, `json_encode`, `number_format`, October's `md` and `app` were added.
  Rewritten constructs read "works on October RS (translated automatically)".
