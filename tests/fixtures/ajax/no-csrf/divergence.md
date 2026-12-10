# Documented difference: AJAX request with an invalid CSRF token

October v4.4.15 (local install, default configuration, `php artisan serve`) accepted this AJAX POST
with an invalid `X-XSRF-TOKEN` header: it ran `contactForm::onSubmit`, stored the message and answered
200. October RS answers 419 with `{"message": "CSRF token mismatch."}`.

## Why October v4 accepts it: by design, not a vulnerability

The October team explained the design (Sam Georges, email, 2026-12-10): an AJAX handler only runs
when the request carries the `X-Requested-With` and `X-AJAX-HANDLER` headers, and a browser cannot
send those headers cross-site without a CORS preflight, which the site does not allow. A forged
cross-site AJAX request therefore never reaches the handler. The form postback path, where the
handler is named in the request body, does check the token.

The E2E suite (F13) agrees on both editions: a forged cross-site form post with `_handler` in the body
runs nothing ("CSRF: forged cross-site form post runs nothing"), and AJAX requests without a token are
recorded, not judged, because they are not a cross-site path.

## What October RS does, and why it stays

October RS keeps Laravel Rust's `PreventRequestForgery` check on every POST, AJAX included (threat
model T11). That is stricter than October v4, not a fix: the only visible effect is that a non-browser
client calling an AJAX handler without a token gets 419 on October RS and 200 on October v4. Matching
October v4 exactly would mean exempting requests that carry both AJAX headers from the token check; it
is a candidate change, not a security issue.
