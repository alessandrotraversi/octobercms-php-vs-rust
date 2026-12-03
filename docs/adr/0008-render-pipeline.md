# 0008 — Render page first, then layout, with a per-render context

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, rust-specialist

## Context

In October, a page's markup can fill layout placeholders with `{% put %}`, and components on the page
can add styles and scripts that the layout prints with `{% styles %}` / `{% scripts %}`. Both require
the page to render before the parts of the layout that print them. Components expose variables to the
page. AJAX handlers render named partials with the same context.

## Decision

1. **Per-request render context** (`RenderContext`): URL parameters, `this.*` values, component
   instances with their exposed variables, placeholder buffers, style and script lists, flash
   messages, partial depth counter, request ID. Stored as a MiniJinja render-local extension so
   functions and filters (`__put`, `__placeholder`, `__styles`) can reach it (fallback in ADR 0006).
2. **Order for a page request:**
   1. Match the route (ADR 0007).
   2. Instantiate the page's and layout's components with resolved properties; run their `on_run`
      hooks (ADR 0009), which add variables and assets to the context.
   3. Render the page markup to a string (collects `{% put %}` content and assets).
   4. Render the layout markup with `__page()` returning the page string.
   5. Without a layout, the page string is the response body.
3. **Partials and content** render through the same environment and context; partial variables are
   a child scope; nesting is capped at 32.
4. **Safe output:** partials, content blocks and component markup are included templates (ADR 0006), so
   their own output is escaped by the same rules as the page; `__page`, `__placeholder`, `__styles`,
   `__scripts` and `__framework` return safe strings; everything else
   is escaped. This list is mirrored in `docs/security/threat-model.md`.
5. **Errors:** render errors map to the original file and line (ADR 0006); debug mode shows them,
   production returns a generic 500 with the request ID.

## Alternatives

- Render the layout first with lazy placeholders: needs MiniJinja to defer output, which it does not.
- Two passes over the layout: wasteful and changes component call counts.

## Consequences

- Placeholders and assets behave as in October for the cases in the parity spec.
- The render context is one value to reason about in tests (`RenderContext::for_test`).

## Deferred

Streaming responses; layouts nested inside layouts (not an October feature as far as the docs show).
