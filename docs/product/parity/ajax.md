# Parity: AJAX framework

Sources: October's AJAX documentation (https://docs.octobercms.com/4.x/ajax/), and the Larajax 3.1.0
client and backend (MIT, https://github.com/larajax/larajax), which October v4.1+ uses for its AJAX
framework. No October CMS code (ADR 0002). Request/response captures from October v4 with the twin
plugin (`tests/fixtures/ajax/`) come with F06; cases below are UNVERIFIED against them until then.

### PAR-AJAX-01 — request
Expected: `POST` to the current page URL; headers `X-Requested-With: XMLHttpRequest`,
`X-AJAX-HANDLER: alias::onHandler` (or `onHandler`), `X-AJAX-PARTIALS: a&b` from
`data-request-update`, `X-AJAX-FLASH: 1` with `data-request-flash`, `X-XSRF-TOKEN` (from the
`XSRF-TOKEN` cookie) and/or `X-CSRF-TOKEN` (from `<meta name="csrf-token">`); body
`application/x-www-form-urlencoded` (or JSON with `data-request-bulk`).

### PAR-AJAX-02 — success envelope
Expected: `200`, `Content-Type: application/json`, `X-AJAX-RESPONSE: 1`, body
`{...data, "__ajax": {"ok": true, "severity": "info", "message": null, "invalid": {}, "ops": [...], "redirect": null}}`;
`ops` items `{"op": "partial", "name", "html"}`, `{"op": "flash", "level", "text"}`,
`{"op": "redirect", "url"}`.

### PAR-AJAX-03 — validation errors
Expected: `422`, `ok: false`, `severity: "error"`, `message` = the first error (Laravel's summary
adds "(and N more errors)"), `invalid` = `{field: [messages]}` in rule order. The client shows each
message in `[data-validate-for="field"]` inside a form with `data-request-validate`.

### PAR-AJAX-04 — errors
Expected: error envelopes with `ok: false`; `severity: "error"` for 4xx, `"fatal"` for 5xx; the
client shows `message`. October RS: 400 invalid handler name, 404 unknown handler, 500 handler
failure; production messages are generic. Exact October statuses UNVERIFIED (captures).

### PAR-AJAX-05 — CSRF
Expected: a request without a valid token is rejected and nothing runs. October RS: `419` (Laravel).

### PAR-AJAX-06 — `{% framework %}` / `{% framework extras %}`
Expected: a script tag for the AJAX client; `extras` adds flash messages, loading indicators and
validation display. October v4's exact URLs and markup UNVERIFIED; October RS serves the Larajax
3.1.0 files `framework.min.js` / `framework-bundle.min.js`.

### PAR-AJAX-07 — `contactForm::onSubmit` (ours, PRD F08)
Expected: `name` 1–100, `email` valid ≤ 254, `message` 1–2,000 (trimmed); success stores one
`demo_messages` row, returns the `contact/result` partial and the flash
"Thanks, your message was sent."; a write failure returns "Your message could not be sent. Please
try again." and no partial.
