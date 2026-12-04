# 0010 — October AJAX protocol from captures; MIT Larajax client, vendored

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, rust-specialist, laravel-specialist, security-specialist

## Context

October's AJAX framework lets markup call server handlers with `data-request="alias::onHandler"`,
update partials with `data-request-update`, show flash messages and validation errors. Since October
v4.1 it is built on Larajax, which is also published as a standalone package (`larajax/larajax`,
JavaScript client plus a Laravel backend). Its README states that it was extracted from the AJAX
framework used in October CMS and that it is licensed under the MIT license (checked on Packagist on
2026-12-03, latest version v3.1.0, published 2026-11-21; the client is installed with
`npm install larajax`). The October RS server side must speak the same wire protocol so existing
theme markup and the client script work. ADR 0002 forbids copying October's own code; Larajax is a
separately licensed MIT package.

## Decision

1. **Protocol from evidence:** request headers, body encoding, response JSON (partial updates,
   redirects, flash, validation errors, error statuses) are specified in
   `docs/product/parity/ajax.md` from October's AJAX documentation and from request/response pairs
   captured on October v4 with the twin plugin (ADR 0013). Nothing is guessed.
2. **Endpoint:** AJAX requests are `POST` to the current page URL, recognized by the protocol's
   headers, and dispatched through the same catch-all route (ADR 0007). The page's components are
   instantiated as for a normal render, then the handler runs.
3. **Handler resolution:** `alias::onX` targets a component alias on the page or layout; bare `onX`
   searches page components, then layout components. Names must match `^on[A-Z][A-Za-z0-9]*$` before
   lookup. PHP handlers in code sections do not exist for October RS (ADR 0011).
4. **Client script: the Larajax client, unmodified.** `{% framework %}` serves the Larajax client
   (npm package `larajax`) at a pinned version, vendored as built files under
   `rust/crates/october-rs/assets/larajax/` with its `LICENSE` file, and recorded in `THIRD_PARTY.md`
   (name, version, license, source URL). Before vendoring, the rust-specialist confirms the `LICENSE`
   file inside the exact npm tarball is MIT. If a future version changes license, the pin stays and a
   new ADR decides. If the Larajax client's protocol differs from what October v4 sends in the
   captures, the captures win and the difference is recorded in `docs/product/parity/ajax.md`.
5. **Security:** CSRF token required on every AJAX request (Laravel Rust's CSRF support if its API fits,
   otherwise a signed double-submit cookie implemented in `framework`); 1 MB body limit; 5 s handler
   timeout; production errors carry no internals.

## Alternatives

- Our own protocol plus a new client: simpler server, but every existing theme's AJAX markup would
  break, which defeats the PoC question.
- Copy October's AJAX JavaScript: forbidden by ADR 0002.
- Write our own minimal client: unnecessary now that Larajax is MIT; kept as the fallback if the
  tarball's LICENSE turns out to differ.

## Consequences

- AJAX parity is only as good as the captured fixtures; F06 must exist before F08's contract is final.
- Using the real Larajax client gives the strongest compatibility evidence: the same script October
  themes already rely on, talking to a Rust server.

## Deferred

File uploads through AJAX, `data-request-confirm` dialogs, polling, and the Larajax "extras" beyond
what `{% framework extras %}` outputs in the captures.

## Amendments

- 2026-12-04 (F08): until October v4 captures exist (F06), the protocol is taken from the Larajax
  3.1.0 client and backend themselves (both MIT; no October CMS code), which is what October v4.1+
  uses. The npm tarball ships no license file; the MIT text and copyright line come from the
  repository's `LICENSE.md` and are vendored with the client (`THIRD_PARTY.md`). `{% framework %}`
  serves `framework.min.js` (core); `{% framework extras %}` serves `framework-bundle.min.js` (core,
  extras, observe); both under `/october-rs/larajax/3.1.0/`, immutable. CSRF uses Laravel Rust's
  `PreventRequestForgery` unchanged: the client reads the encrypted `XSRF-TOKEN` cookie and sends
  `X-XSRF-TOKEN`; a missing token is `419`. The fallback route carries `LimitBody::bytes(1 MiB)`, so a
  larger body is `413` before the handler runs. The handler runs in its own task under
  `laravel::task::timeout(5 s)`; a panic or timeout is a generic fatal response. Components' `run`
  is not called for AJAX requests (October's AJAX cycle does not render the page); the requested
  partials render with `this`, the components and the handler's variables. Statuses: 200 ok, 400
  invalid handler name, 404 unknown handler or page, 422 validation, 500 handler failure.
