# October's own demo theme (v1) on October RS

The official October CMS demo theme for v4 ships with an October install (licensed) and is not
public. Its v1 predecessor is public (read-only subtree split, `github.com/octoberrain/demo-theme`,
commit `5314ecd2c31bc4dd17e665ab90e82facec3e4850 2019-09-10`). We ran it on October RS on 2026-12-04, **unchanged** and **not committed**
(AGENTS.md: the official demo theme is used for private testing only).

## `october-rs compat:check`

`2 unsupported, 13 rewritten, 8 supported in 14 files` (exit 2):

| File | Line | Finding |
| --- | --- | --- |
| `pages/ajax.htm` | 5 | PHP code section with `onTest()` (unsupported) |
| `pages/plugins.htm` | 5 | component `demoTodo` from October's demo plugin (unsupported) |

Everything else — layout, partials, three content files (`.htm`, `.txt`), `{% styles %}`,
`{% scripts %}`, `{% framework %}`, `{% component %}`, five routed pages including `/404` and
`/error` — is supported or rewritten automatically.

## Served by `october-rs serve` (debug build, SQLite)

| Request | Status | Result |
| --- | --- | --- |
| `/` | 200 | full page, 7,442 bytes, title "October CMS - Demonstration" |
| `/demo/ajax` | 200 | full page, 5,935 bytes; one warning: PHP code section skipped |
| `/demo/plugins` | 500 | `pages/plugins.htm:5: unknown component \`demoTodo\`` (as predicted) |
| `/nope` | 404 | the theme's 404 page |

The page that fails is the one `compat:check` flagged. The AJAX demo's `onTest` handler lives in
the PHP section, so its buttons would answer "handler not found" (ADR 0011).

## What it means

- An October theme written for v1 renders on October RS without its author touching it, except for
  PHP code sections and plugin components, which are the two limits the proposal states.
- HTML parity with October (v1 or v4) is not measured here; that needs captures from a running
  October v4 (F06).
