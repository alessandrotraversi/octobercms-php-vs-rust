# 0007 — October RS router behind one catch-all framework route

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, rust-specialist, laravel-specialist

## Context

October pages declare their own URL in the settings section: `url = "/blog/:page?1"`. Patterns use
required parameters (`:slug`), optional ones (`:slug?`), defaults (`:page?1`) and regular-expression
constraints (`:id|^[0-9]+$`). Pages can be added or edited at runtime (ADR 0005). Laravel Rust's
router is configured in code at startup, and `|page` must generate URLs from page names.

## Decision

1. **One framework route:** `framework` registers the page router with Laravel Rust's `route.fallback(...)`
   (ADR 0021), which receives every unmatched request in the `web` group (plus static
   assets under `/themes/<theme>/assets/` and `/storage/app/media/`). Everything else is matched by the
   October RS router in `routing`.
2. **Router:** pages compile into a segment trie with per-parameter matchers. Precedence and
   parameter semantics follow `docs/product/parity/routing.md`, captured from October v4 where the
   docs are silent.
3. **Rebuild on change:** the route table is an immutable value swapped atomically (`ArcSwap`) when the
   page set or any `url` changes.
4. **Conflicts:** two pages whose patterns can match the same path are detected at build time and
   reported with both files and lines; the server still starts; `october-rs routes` and `compat:check`
   list them.
5. **URL generation:** `routing::url_for(page_name, params)` fills parameters, omits trailing optional
   ones, and errors on a missing required one. `|page` calls it.
6. **404:** no match renders the theme's `404` page with status 404, or a plain fallback.
7. **Regex constraints** use the `regex` crate with a size limit; patterns that fail to compile are
   load errors with file and line.

## Alternatives

- Register each page as a framework route: startup-only, so live edits would need a restart.
- Linear scan of patterns: simple, but slower and order-dependent at 1,000 pages.

## Consequences

- Live routing works and stays fast (target under 20 µs per match at 1,000 pages).
- Laravel Rust's route features (route model binding, compile-time URL macros) are not used for pages.

## Deferred

Trailing-slash policy beyond "ignored" until an October v4 capture confirms it.

## Amendments

- 2026-12-04 (F04): the route table is a precedence-ordered list with an index on the first static
  segment (lowercased) plus a list of routes that start with a parameter; matching walks both in
  precedence order. Measured 3.0 µs per match at 1,000 pages (release, 4-core container), so a trie
  was not needed. The table is an `Arc<Table>` swapped under a `Mutex` (no `arc-swap` dependency).
  It is checked against the page files every 250 ms; a request that finds no page lists the folder
  again (at most every 100 ms) so a new page is routable on the next request. Precedence: segment by
  segment, static < constrained parameter < parameter < optional < wildcard < optional wildcard,
  then shorter pattern, then file name (UNVERIFIED against October, F06). Wildcards (`:p*`, `:p?*`)
  are implemented as the docs describe. The 404 page is the page whose `url` is `/404`. Until F05
  renders pages, a matched page answers with a plain-text summary (page, url, parameters).
