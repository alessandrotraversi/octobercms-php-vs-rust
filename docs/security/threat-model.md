# Threat model — October RS PoC

Scope: what a visitor can send to an October RS server, and what a theme can make it do. Owner:
security-specialist. Updated with each feature that touches requests, files or output.

## Assets and trust

| Input | Trust | Notes |
| --- | --- | --- |
| HTTP requests (path, query, headers, body) | untrusted | every visitor |
| Theme files (`themes/<name>/`) | trusted as code by the site owner, but parsed defensively | a theme from a marketplace may be careless |
| Environment (`.env`, `APP_*`) | trusted | never printed |

## Threats and controls

| # | Threat | Control | Feature / test |
| --- | --- | --- | --- |
| T1 | Path traversal through asset URLs (`../`, `%2e%2e`, absolute paths, symlinks out of the theme) | names resolved inside the canonical theme root; refusals are 404 and logged as `security` warnings | F02 · `traversal_attempts_return_404`, `security_events_are_logged` |
| T2 | Path traversal through template names (`{% partial "../../x" %}`, `{% content %}`, `layout =`) | the same resolver for every theme file lookup; failures read as "not found" | F02/F05 · `path::tests::*` |
| T3 | Resource exhaustion by theme files (huge or numerous files) | 1 MiB per template, 2,000 template files | F02 · `inspect_reports_invalid_utf8_and_size` |
| T4 | Script injection through printed variables | autoescape on for every template; Twig-compatible escaping of `& < > " '` | F03/F05 · `page_renders_inside_its_layout` |
| T5 | Unbounded recursion (`partial` including itself) | 32 partial levels, then a render error; MiniJinja recursion limit above it | F05 · `thirty_two_partial_levels_render_and_thirty_three_stop` |
| T6 | Information disclosure in error pages | production (APP_DEBUG off): generic 500 with request ID only; details in the log | F05 · `production_errors_hide_details` |
| T7 | PHP in theme code sections executed | never executed; one warning per file per process | F05 (ADR 0011) · `code_sections_warn_once_per_file` |
| T8 | ReDoS through `url` constraints | `regex` crate (linear time) with a 1 MiB compiled-size limit | F04 · `pattern::tests::invalid_patterns` |
| T10 | SQL injection through component properties or URL parameters | parameterized `db::query!` bindings only; numeric properties validated before use | F07 · `framework::store` |
| T11 | Cross-site request forgery on AJAX handlers | Laravel Rust `PreventRequestForgery` on every POST; the token is the encrypted `XSRF-TOKEN` cookie (shared `APP_KEY`, so any replica checks it) | F08 · `contact_form_success_validation_and_csrf` (419). October v4 relies on the AJAX headers instead (they need a CORS preflight cross-site) and checks the token on form postbacks; see `tests/fixtures/ajax/no-csrf/divergence.md` |
| T12 | Calling arbitrary code through `X-AJAX-HANDLER` | names must match `^on[A-Z][A-Za-z0-9]*$` before lookup; only handlers a component lists can run | F08 · `handler_names_are_checked_before_lookup` |
| T13 | Memory exhaustion through large AJAX bodies | `LimitBody` 1 MiB on the page route: 413 before reading | F08 · `handler_names_body_limit_and_production_messages` |
| T14 | A slow or panicking handler blocking the server | handler in its own task with a 5 s timeout; generic error | F08 · `framework::pages::ajax_reply` |
| T15 | Internals in AJAX errors | production messages are generic; details logged | F08 · `production_hides_internals_and_layout_handlers_are_found` |
| T16 | Theme-set headers or asset paths abused (`[resources]`) | `Set-Cookie`, `Content-Length`, `Transfer-Encoding`, `Connection`, `Host`, `X-Request-Id` refused; names `[A-Za-z0-9-]`; no line breaks; asset paths without `..` or empty segments, always under `assets/` | F14 · `resources_inject_assets_vars_and_headers`, `resources::tests` |
| T9 | Directory scans triggered by 404 floods | the page folder is listed again on a miss at most every 100 ms | F04 · `Router::find` |

## Safe (unescaped) output

Everything a template prints is escaped, except these, which return HTML on purpose (ADR 0008):

| Source | Why it is safe | Feature |
| --- | --- | --- |
| `\|raw` | the theme author asks for it explicitly | F03 |
| `{% page %}` (`__page`) | the page's own rendered (escaped) output | F05 |
| `{% placeholder %}`, `{% styles %}`, `{% scripts %}`, `{% meta %}` | rendered `{% put %}` blocks (escaped when rendered); `put name = value` escapes the value | F05 |
| `{% content %}` (`__content`) | theme content files; `{name}` variables are escaped, `.txt` is escaped whole | F05 |
| `{% partial %}` | an included template, escaped by the same rules | F05 |
| `{% framework %}` | a `<script>` tag for the vendored Larajax client, built by October RS | F08 |
| `{% component %}` | component markup, an included template | F07 |
