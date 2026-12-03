# 0011 — PHP code sections are recorded, never executed

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, security-specialist, pm-october

## Context

October templates may contain a PHP code section with lifecycle functions (`onStart`, `onInit`,
`onEnd`) and AJAX handlers. October RS cannot run PHP, and embedding a PHP interpreter would defeat the
purpose and add a large attack surface. Theme authors must not be surprised by silently missing logic.

## Decision

1. The loader stores the code section's text and line range; nothing parses it as PHP beyond detecting
   function names with a simple pattern (`function on[A-Z]\w*`) for reporting.
2. The page still renders without the code. Variables the code would have set are undefined; output
   follows the undefined-variable behavior chosen in ADR 0006.
3. The first time a file with a code section renders in a process, one warning is logged with the
   file, the line range and the functions found.
4. `compat:check` reports every code section as `unsupported`, naming the functions and explaining
   that PHP cannot run on October RS and that the logic must move into a component.
5. AJAX calls to handlers that exist only in a code section fail as "handler not found".

## Alternatives

- Refuse to serve pages with code sections: safer for correctness, but hides how much of a theme
  does work; the report is the better signal.
- Translate simple PHP to Rust or templates: unbounded scope, and wrong often enough to mislead.
- Embed PHP: contradicts the product.

## Consequences

- Themes that rely on code sections render incompletely, by design, and the report says so.
- The demo theme contains exactly one such page (`pages/legacy.htm`) to show the behavior.

## Deferred

A `--strict` serve mode that returns 500 for pages with code sections, if reviewers prefer it.
