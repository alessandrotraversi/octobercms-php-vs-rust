# Test plan: golden comparisons with October v4

Reference fixtures live in `tests/fixtures/<topic>/<case>/` (`october-parity` skill). They are
captured from a local October v4 with the `OctoberRs.Demo` twin plugin (F06) by
`scripts/capture-v4.py`, and compared with October RS by the golden tests of the owning feature.

## Values stripped at capture time

Replaced by fixed markers before `expected/` is written; each capture's `capture.md` lists what was
stripped.

| Marker | What |
| --- | --- |
| `{{csrf}}` | CSRF token in `<meta name="csrf-token">` and hidden `_token` inputs |
| `{{session_key}}` | hidden `_session_key` inputs |
| (dropped) | `Set-Cookie` and `Date` headers; only the status line, `content-type`, `location` and `x-ajax-response` are kept |

## Normalizations allowed in comparisons

Adding one needs a line here with the reason.

| ID | Normalization | Reason |
| --- | --- | --- |
| N1 | Collapse runs of whitespace between tags to one newline | Both engines keep template whitespace; indentation inside partials is not behavior |
| N2 | Replace the origin `http://127.0.0.1:<port>` in absolute URLs with `{{origin}}` | The two editions run on different ports |
| N3 | Compare the `{% framework %}` and `{% styles %}`/`{% scripts %}` output by the asset names, not by the full URL | October serves its AJAX framework from its own module path; October RS serves Larajax from `/october-rs/larajax/` (ADR 0010) |
| N4 | AJAX JSON compared as parsed JSON, key order ignored | JSON key order carries no meaning |
| N6 | Replace the edition's own origin (`http://php.octoberbench.localhost`, `http://rust.octoberbench.localhost`) with `{{origin}}` | In the cluster each edition has its own ingress host (F13) |
| N5 | Ignore the HTTP reason phrase (`422 Unprocessable Content` vs `Unprocessable Entity`) | It comes from the web server, not from October |

## Running the comparison

`python3 scripts/golden-check.py` replays every case against October RS (`./scripts/init.sh`) and
prints SAME, DIFF or DIVERGES. A case with `divergence.md` is a deliberate, documented difference.
First run, 2026-12-04: 13 of 14 cases match October v4.4.15 after N1–N5; `ajax/no-csrf` differs on
purpose: October RS also checks the token on AJAX requests, which October v4 does not need to
(see the case's `divergence.md`).

## Cases

`tests/fixtures/{rendering,routing,components,ajax}/` (F06). After capturing `ajax/contact-valid`,
reseed October v4 (`php artisan octoberrs:demo-seed`): the capture stores one message.
