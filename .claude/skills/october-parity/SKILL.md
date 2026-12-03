---
name: october-parity
description: How to specify and verify October CMS parity for October RS — writing parity specs, capturing reference fixtures from a local October v4 install, and comparing October RS output against them. Load when writing a parity spec, capturing or editing anything in tests/fixtures/, writing golden-output tests, or when a spec/contract describes behavior that must match October CMS.
---

# October parity

The PoC claims an October theme runs on October RS unchanged. That claim is only as good as the
evidence that October RS produces what October v4 produces. This skill defines that evidence.

## 1. Parity spec — `docs/product/parity/<topic>.md`

One file per topic (`theme-file-format`, `routing`, `twig-tags`, `filters`, `components`, `ajax`,
`compat-check`). Each behavior is a numbered case:

```markdown
### PAR-ROUTING-03 — optional URL parameter with default
Source: https://docs.octobercms.com/<path>   (or OBSERVED (October v4.x.y) / UNVERIFIED)
Input:  pages/blog.htm with `url = "/blog/:page?1"`
Request: GET /blog
Expected: 200, `{{ this.param.page }}` renders `1`
Fixture: tests/fixtures/routing/optional-param-default/
```

Rules: every case has a source; nothing comes from October's PHP source code; `UNVERIFIED` cases may
not be used as contract items until verified.

## 2. Reference fixture — `tests/fixtures/<topic>/<case>/`

```
theme/              minimal October theme snippet (our own files, never the official demo theme)
request.http        exact request(s): method, path, headers, body
expected/           captured October v4 output: response.html | response.json | headers.txt
capture.md          October version, PHP version, date, exact capture command, notes
```

Capture procedure (laravel-specialist):

1. Run October v4 locally (never a third-party site). Copy `theme/` into its `themes/` folder and
   activate it.
2. Issue `request.http` with `curl -sS -D expected/headers.txt -o expected/response.html ...` (AJAX:
   send the October AJAX headers the docs describe and save the JSON body).
3. Strip only volatile values (CSRF tokens, session cookies, timestamps) and record each stripped value
   in `capture.md`.
4. Commit theme snippet + expected output + `capture.md`. Never commit the official demo theme or its
   output.

## 3. Golden comparison (qa-engineer, rust-specialist)

- A test renders each fixture's `theme/` with October RS for `request.http` and compares with
  `expected/`.
- Allowed normalizations are listed once, in `docs/qa/test-plan.md` (e.g. collapse whitespace between
  tags, sort attributes). Adding one requires a line there with the reason.
- A mismatch prints a unified diff and the fixture path.

## 4. compat:check corpus — `tests/fixtures/compat/<case>/`

Each case holds a `theme/` snippet and `expected-report.json` with one entry per finding:
`{ "file", "line", "construct", "status": "supported|supported-with-rewrite|unsupported", "reason" }`.
PHP code sections are always `unsupported` with a reason that says they cannot run on October RS.

## 5. Using parity in FDD contracts

When `spec-writer` builds `contract.md` for an October-behavior feature, contract items reference the
parity case ID and fixture path in their `then` bullets (e.g. "response body equals
`tests/fixtures/routing/optional-param-default/expected/response.html` after normalization N1").
The fixture directory is listed under Prerequisites → Static inputs.
