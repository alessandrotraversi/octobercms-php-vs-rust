# Deliberate divergence: invalid CSRF token

October v4.4.15 (local install, default configuration, `php artisan serve`) accepted this AJAX POST
with an invalid `X-XSRF-TOKEN` header: it ran `contactForm::onSubmit`, stored the message and answered
200. Whether that comes from October's CSRF settings or from how its AJAX route treats the header was
not investigated (no October source is read, ADR 0002).

October RS keeps Laravel Rust's CSRF check (`PreventRequestForgery`) and answers 419 with
`{"message": "CSRF token mismatch."}`. Accepting forged requests would be a security regression,
so this difference is intentional (threat model T11). To discuss with the October team.
