# Spec: Page Rendering

## 1. Technical Overview

F05 renders a matched page (F04) from its translated markup (F03) and the theme files (F02): page
first, then its layout (ADR 0008). It adds the October functions and filters the translated source
calls, content blocks, `this.*` globals, and debug/production error pages.
Parity: `docs/product/parity/rendering.md`. Security: `docs/security/threat-model.md`.

## 2. Architecture Impact

- New module `october_rs::render` (no Laravel Rust imports):
  - `Engine` — one MiniJinja environment per generation, loader backed by the theme cache,
    rebuilt when a loaded template changes; `reply(path)` and `render(match)`.
  - `RenderState` — per-request params, placeholder buffers, `once` set, page body.
  - `functions` — `__partial_template`, `__content`, `__page`, `__placeholder`,
    `__has_placeholder`, `__put`, `__put_value`, `__styles`, `__scripts`, `__meta`, `__framework`,
    `__flash`, `__component*` (F07), filters `page`, `theme`, `media`.
  - `content` — `{name}` substitution, Markdown (pulldown-cmark, MIT), text escaping.
- Translator (F03) changes: `{##}` after tag→output replacements; `__depth` for partials.
- `routing::UrlError` wording follows the PRD.
- Framework: the fallback handler runs `Engine::reply` on a blocking task and adds `x-request-id`
  to error responses.
- New dependency: `pulldown-cmark` 0.13 (MIT), HTML feature only.

## 3. Technical Decisions

- Context value `__render` (MiniJinja object) carries the render state across the page and layout
  renders.
- Errors are mapped to the innermost template and line; wording per PRD (`(from file:line)`,
  `at file:line` for recursion).
- Production errors: generic page with a 16-hex request ID; details go to the log only.

### Assumptions (decisions taken without an interview; review and override if needed)

- `this.page.id` is the page path below `pages/` without `.htm`, `/` → `-`.
- `{% styles %}`, `{% scripts %}`, `{% meta %}` print the placeholder of the same name.
- Content `{name}` values are escaped; unknown names are left as written.
- `{% framework %}` and `{% flash %}` produce nothing until F08.

## 4. Component Overview

| Component | Responsibility |
| --- | --- |
| `render::Engine` | environment generations, `reply`, `render`, error pages |
| `render::functions` | October functions and filters |
| `render::content` | content blocks |
| `framework::pages::page` | fallback HTTP handler |

## 5. Interfaces and Error Handling

- 200 `text/html` for a page; 404 with the `/404` page or plain `Page not found`; 500 on render errors
  with `x-request-id`.
- Debug page: message, `file:line`, 5-line excerpt (2 before, 2 after), request ID.
- Production page: "Something went wrong" + request ID; log line `request_id=<id>` with the message.

## 6. Data Model

None.

## 7. Testing Strategy

- Unit: put modes, request IDs, partial depth boundary (32 ok, 33 stops), unsupported constructs.
- Integration (`october-rs-cli/tests/render.rs`): full page in layout (exact HTML), params and
  `|page`, code-section warning once, partial edit reload, debug errors (four PRD messages, excerpt),
  production errors (no leaks, request ID in header, body and log).
- F04 routing tests now check rendered pages.
