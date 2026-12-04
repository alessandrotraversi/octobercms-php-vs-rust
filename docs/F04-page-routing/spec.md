# Spec: Page Routing

## 1. Technical Overview

F04 maps request paths to theme pages using each page's `url` setting (October syntax) and builds
URLs from page names. Behavior: `docs/product/parity/routing.md`. Design: ADR 0007 (amended).

## 2. Architecture Impact

- New module `october_rs::routing` (no Laravel Rust imports):
  - `pattern` — parse `url` patterns (static, `:p`, `:p?`, `:p?default`, `:p|regex`, `:p*`, `:p?*`),
    match decoded path segments, precedence key, shape for conflicts.
  - `table` — immutable `Table`: precedence-ordered routes, first-segment index, conflicts, errors,
    `find`, `not_found_page`, `url`.
  - `Router` — live table for a `Theme`: re-checked every 250 ms, rescanned on a miss (≤ every 100 ms);
    `problems` and `describe` for startup and the `routes` command.
- Framework adapter: `route.fallback(pages::page)` replaces the `GET /` placeholder route; the active
  router is installed at startup; `routes` console command.
- New dependency: `regex` (MIT/Apache-2.0), with a 1 MiB compiled-size limit per constraint.

## 3. Technical Decisions

- Matching uses decoded segments; statics compare lowercased; trailing and repeated slashes ignored.
- Conflicts are pages with identical shapes (same statics and parameter kinds, names ignored); the
  first in precedence order is used, the conflict is reported.
- `url` generation: explicit parameters, then the current page's, then optional ones dropped from the
  end; a missing required one is an error. Values are percent-encoded (wildcards keep `/`).
- Until F05, a matched page answers 200 with a plain-text summary; the 404 page answers 404 with its
  summary; no 404 page → 404 `Page not found`; `/` with no pages keeps F01's placeholder text.

### Assumptions (decisions taken without an interview; review and override if needed)

- Precedence and trailing-slash behavior are ours until October v4 captures exist (F06).
- The PRD's `pages/404.htm` was replaced by "the page whose `url` is `/404`" (October docs).

## 4. Component Overview

| Component | Responsibility |
| --- | --- |
| `routing::pattern::parse` / `Pattern::matches` | one page's pattern |
| `routing::Table` | all pages: find, 404 page, url, conflicts |
| `routing::Router` | live table for the active theme |
| `framework::pages::page` | fallback HTTP handler |
| `framework::commands::routes` | `october-rs routes` |

## 5. Interfaces and Error Handling

- Startup (stderr): `october-rs: route conflict: <a>:<line> (`<url>`) and <b>:<line> (`<url>`) match the same paths; <a> is used`,
  `october-rs: route error: <file>:<line>: invalid url `<url>`: <reason>`; stdout `october-rs: <n> routes`.
- `october-rs routes`: table `PAGE  URL  PARAMETERS`, `<n> routes`, then conflicts and errors.
- `url()` errors: `page "<name>" not found`, `page "<name>" needs parameter "<param>"` (the PRD F05 wording).

## 6. Data Model

None.

## 7. Testing Strategy

- Unit: pattern parsing/matching/rank/shape, table precedence, conflicts, errors, URL generation,
  router reload (add, change, delete).
- Integration (`october-rs-cli/tests/routing.rs`): parity cases over HTTP, 404 page and plain 404,
  new and deleted pages without restart, startup report, `routes` output.
- `|page` through a MiniJinja filter; release benchmark with 1,000 pages.
