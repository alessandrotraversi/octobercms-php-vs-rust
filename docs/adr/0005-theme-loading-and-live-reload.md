# 0005 — Runtime theme loading, cache by path and mtime

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, rust-specialist, security-specialist

## Context

October authors edit theme files and reload the browser; a rebuild or restart would break that habit
and the PoC's promise. Laravel Rust compiles application code into one binary, but it also reads views
from disk at runtime, so runtime file loading fits the framework. Parsing and translating on every
request would waste the performance we want to show. Theme names that come from templates or URLs
(partials, content, assets) are an attack surface.

## Decision

1. **Load at runtime** from `OCTOBER_RS_THEME`. On startup, scan the folder and parse every template
   once, so routing has the full page list and load errors surface early.
2. **Cache** parsed and translated templates in a concurrent map keyed by canonical path, storing the
   file's modification time and size. Before using an entry on a request, check the file's metadata;
   if it changed, re-parse and re-translate that file only.
3. **Directory changes** (new or deleted pages) are detected by re-reading the `pages/` directory
   listing at most once per second, in `debug` and `production` alike; the route table is rebuilt
   when the listing changes. A file-watcher (`notify`) is not used in the PoC.
4. **No blocking I/O on Tokio workers:** metadata checks and reads go through `spawn_blocking` or are
   served from the cache; the check is skipped when the last check of that file is under 250 ms old.
5. **Path safety:** names are joined to the theme folder, normalized, and the canonical path must start
   with the canonical theme folder; symlinks leaving it are refused. Asset requests use the same
   function. Refusals return 404 and log a security event.
6. **Limits:** 1 MB per template file, 2,000 template files per theme.

## Alternatives

- Compile the theme into the binary (`embed!`): fastest, but kills live editing and contradicts the
  premise.
- File-watcher only: lower per-request cost, but platform quirks (macOS FSEvents batching, editors
  writing via rename) make "visible on the next request" unreliable.
- No cache: simplest, but parse and translate cost would dominate the benchmark.

## Consequences

- One `stat` per used template file per request at most every 250 ms; negligible next to rendering.
- An edit becomes visible within 250 ms plus one request, inside the PRD's 1-second objective.
- The benchmark measures the steady state, where every check is a cache hit.

## Deferred

A production mode that skips metadata checks entirely (deploy-time immutable themes).
