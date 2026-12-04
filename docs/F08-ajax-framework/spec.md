# Spec: AJAX Framework

## 1. Technical Overview

F08 makes October's `data-request` markup work on October RS: the vendored Larajax 3.1.0 client
(MIT) talks to an endpoint on the page URL that resolves `alias::onHandler`, runs the component's
handler and answers with Larajax envelopes (partials, flash, validation). The contact form is the
working example. Protocol: `docs/product/parity/ajax.md`. Design: ADR 0010 (amended).

## 2. Architecture Impact

- New module `october_rs::ajax` (no Laravel Rust): client constants and files, handler-name rules,
  `AjaxRequest` (headers + form/JSON body), `AjaxResponse` (envelope, statuses, JSON).
- `component`: `Component::handle`, `HandlerContext`, `HandlerResult`, `MessageStore`,
  `contactForm::onSubmit` with Laravel's validation messages; `MemoryStore` stores messages.
- `render::Engine::ajax`: route → prepare → resolve handler (alias, or page then layout) → run →
  render requested partials.
- Framework: POSTs with `X-AJAX-HANDLER` go to `ajax_reply` (task + 5 s timeout); `LimitBody` 1 MiB on
  the fallback route; `GET /october-rs/larajax/{version}/{file}`; `DbStore` inserts messages;
  `{% framework %}` prints the script tag.
- `serde_json` `preserve_order` (field errors keep rule order).
- Vendored files: `rust/crates/october-rs/assets/larajax/3.1.0/` (+ `LICENSE.md`, `SHA256SUMS`),
  recorded in `THIRD_PARTY.md`.
- `shared/component-markup/contactForm/default.htm`: `data-request-validate`, `data-validate-for`
  spans, `data-attach-loading`; no HTML `required` (server validation is the one under test).

## 3. Technical Decisions

- CSRF: Laravel Rust's middleware as is (XSRF cookie), 419 on failure.
- Components do not `run` during AJAX requests.
- Production hides internal messages behind "Something went wrong. Please try again."

### Assumptions (decisions taken without an interview; review and override if needed)

- Status codes: invalid names 400; unknown handlers 400 with "AJAX handler '<alias::onX>' was not
  found." (October v4.4.15 capture `tests/fixtures/ajax/unknown-handler/`, F06; was 404 before the
  captures). Envelopes follow the captures: `invalid` is `[]` when empty, `message` is the first
  validation error only, partial HTML has no trailing newline.
- Flash messages after a full page load (session flash) are out of scope; AJAX flash only.

## 4. Component Overview

| Component | Responsibility |
| --- | --- |
| `ajax::{HandlerName, AjaxRequest, AjaxResponse}` | protocol |
| `component::contact_form` | `onSubmit` |
| `render::Engine::ajax` | resolution, execution, partials |
| `framework::pages::{ajax_reply, client}` | HTTP |
| `framework::store::DbStore` | message inserts |

## 5. Interfaces and Error Handling

- 200 success; 400 `invalid handler name `<name>``; 400 `AJAX handler '<alias::onX>' was not found.`;
  422 validation; 419 CSRF; 413 body over 1 MiB; 500 handler failure (`Your message could not be
  sent. Please try again.`) or panic/timeout (generic).

## 6. Data Model

Writes `demo_messages` (name, email, message, created_at).

## 7. Testing Strategy

- Unit: names, request parsing, envelopes, validation messages.
- Engine (memory store): success, bare handler, validation, failed write, name rules, production
  messages, layout handler, missing partial, framework tags.
- Integration (SQLite): CSRF with real cookies, rows counted, 413, client file route.
- Browser (`tests/browser/contact_form.py`, Playwright + Chrome): validation shown next to the field,
  values kept, result partial and flash, no document reload.
