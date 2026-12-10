# Parity: AJAX framework

Sources: October's AJAX documentation (https://docs.octobercms.com/4.x/ajax/), and the Larajax 3.1.0
client and backend (MIT, https://github.com/larajax/larajax), which October v4.1+ uses for its AJAX
framework. No October CMS code (ADR 0002). Request/response captures from October v4 with the twin
plugin (`tests/fixtures/ajax/`, October v4.4.15) verify the cases marked OBSERVED; `scripts/golden-check.py`
replays them against October RS.

### PAR-AJAX-01 — request
Expected: `POST` to the current page URL; headers `X-Requested-With: XMLHttpRequest`,
`X-AJAX-HANDLER: alias::onHandler` (or `onHandler`), `X-AJAX-PARTIALS: a&b` from
`data-request-update`, `X-AJAX-FLASH: 1` with `data-request-flash`, `X-XSRF-TOKEN` (from the
`XSRF-TOKEN` cookie) and/or `X-CSRF-TOKEN` (from `<meta name="csrf-token">`); body
`application/x-www-form-urlencoded` (or JSON with `data-request-bulk`).

### PAR-AJAX-02 — success envelope
Expected: `200`, `Content-Type: application/json`, `X-AJAX-RESPONSE: 1`, body
`{...data, "__ajax": {"ok": true, "severity": "info", "message": null, "invalid": [], "ops": [...], "redirect": null}}`
(`invalid` is an empty list when there are no field errors; partial HTML has no trailing newline);
`ops` items `{"op": "partial", "name", "html"}`, `{"op": "flash", "level", "text"}`,
`{"op": "redirect", "url"}`. OBSERVED: `tests/fixtures/ajax/contact-valid/`.

### PAR-AJAX-03 — validation errors
Expected: `422`, `ok: false`, `severity: "error"`, `message` = the first error only (no
"(and N more errors)"), `invalid` = `{field: [messages]}` in rule order. OBSERVED:
`tests/fixtures/ajax/contact-invalid*/`. The client shows each
message in `[data-validate-for="field"]` inside a form with `data-request-validate`.

### PAR-AJAX-04 — errors
Expected: error envelopes with `ok: false`; `severity: "error"` for 4xx, `"fatal"` for 5xx; the
client shows `message`. Unknown handler: `400`, "AJAX handler 'alias::onName' was not found."
(OBSERVED, `tests/fixtures/ajax/unknown-handler/`). October RS: 400 invalid handler name, 400
unknown handler, 500 handler failure; production messages are generic.

### PAR-AJAX-05 — CSRF
Expected: a request without a valid token is rejected and nothing runs. October RS: `419` (Laravel).
OBSERVED difference: October v4.4.15 with its default configuration accepted an invalid
`X-XSRF-TOKEN` on an AJAX request and ran the handler. This is by design (October team, 2026-12-10):
AJAX handlers need `X-Requested-With` and `X-AJAX-HANDLER`, which a browser cannot send cross-site
without a CORS preflight, and the form postback path checks the token. October RS checks the token on
AJAX too, which is stricter (`tests/fixtures/ajax/no-csrf/divergence.md`).

### PAR-AJAX-06 — `{% framework %}` / `{% framework extras %}`
Expected: a script tag for the AJAX client; `extras` adds flash messages, loading indicators and
validation display. OBSERVED (October v4.4.15, production, F13 E2E): `{% framework extras %}` prints
`<script src="…/framework-bundle.js"></script>` and, on the next line,
`<link rel="stylesheet" property="stylesheet" href="…/framework-extras.css">`. October RS prints the
same tags with its own paths (N3 compares file names): Larajax 3.1.0's `framework.js` /
`framework-bundle.js`, and its own `framework-extras.css` (October's stylesheet is not copied;
ours only hides validation messages until Larajax shows them, as Larajax injects the rest).
`{% framework %}` alone is UNVERIFIED (assumed `framework.js`).

### PAR-AJAX-07 — `contactForm::onSubmit` (ours, PRD F08)
Expected: `name` 1–100, `email` valid ≤ 254 (Laravel's `email` rule: `a@b` passes, OBSERVED),
`message` 1–2,000 (trimmed); success stores one
`demo_messages` row, returns the `contact/result` partial and the flash
"Thanks, your message was sent."; a write failure returns "Your message could not be sent. Please
try again." and no partial.
