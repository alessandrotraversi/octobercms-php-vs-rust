# Spec: E2E Suite on Kubernetes

## 1. Technical Overview

`tests/e2e/run.sh` (`mise run e2e`) deploys each edition at 1, 2 and 3 pods on the F12 cluster
(reseeding each time), runs `tests/e2e/suite.py` against the ingress, counts the requests each pod
served from its logs, and `tests/e2e/report.py` writes the report and the pass/fail table.

## 2. Scope

**Included:** everything in PRD F13. An access line per request in October RS (the PHP edition already
has nginx's) so the load-balancing check has evidence.
**Deferred:** nothing.

## 3. Technical Decisions

1. **Runs from the Mac**, through the k3d load balancer on `127.0.0.1:80` with each edition's Host
   header: the same path users take. No sticky sessions (ADR 0020), so a session's requests spread
   over the pods.
2. **Browser:** Playwright for Python with the Mac's Google Chrome (`channel="chrome"`, no browser
   download), `--host-resolver-rules` mapping `*.octoberbench.localhost` to 127.0.0.1; axe-core via
   `axe-playwright-python` 0.1.10; Python from `mise.toml` in `.venv-e2e` (git-ignored).
3. **Pages and statuses:** `/`, `/about`, `/blog`, `/blog/2`, `/blog/post/demo-post-01`, `/contact`,
   `/legacy` → 200; `/no-such-page`, `/blog/post/no-such-post` → 404. `/legacy` (PHP code section,
   ADR 0011) is not compared between editions: October RS skips its code by design.
4. **HTML equality:** the normalized HTML (golden-check N1–N3 plus N6: the edition's own origin) of
   every compared page, October v4 against October RS, at each pod count.
5. **Contact form:** one session, 50 consecutive valid AJAX submissions, each must answer 200 with
   `ok: true`; `demo_messages` must grow by exactly 50 (counted in MariaDB through `kubectl exec`).
   Then a validation error (422, `message` field), a flash message, and a forged submission as
   another site can make a visitor's browser send it: a plain form POST (no custom headers, which
   would need a CORS preflight), the visitor's cookies, a cross-site `Origin`, `_handler` in the
   body, no token. It must store nothing. AJAX requests without a token (with and without a
   cross-site `Origin`) are recorded, not judged: their custom headers cannot be sent cross-site by
   a browser. October v4.4.15 ran the handler for both AJAX variants (runs of 2026-12-05).
6. **Load balancing:** after each combination, the number of requests each pod logged since the suite
   started: nginx access lines (PHP) and `october_rs::access` events (Rust), Kubernetes probes left
   out on both (the access event skips `kube-probe/` user agents). Every pod must show at least one.
7. **Report:** `tests/e2e/reports/<date>[-n]/report.json` and `report.md` with a check × combination
   table and, for each failure, the check, edition, pod count and the request and response.
8. **Access log in October RS:** `tracing::info!(target: "october_rs::access", status)` per page or
   AJAX request, inside the framework's request span (method, path, id). Both editions now log every
   request, which keeps the benchmark even (nginx already did for PHP).

### Assumptions
- Google Chrome is installed on the benchmark machine (`E2E_CHROME` names another executable).
- The October v4 capture accepted an invalid `X-XSRF-TOKEN` (`tests/fixtures/ajax/no-csrf/divergence.md`);
  F13 checks the PRD case, a request with no token at all. If October v4 accepts that too, the
  check fails for the PHP edition and the report shows it; it is not hidden.

## 4. Component Overview

| Path | Responsibility |
| --- | --- |
| `tests/e2e/run.sh` | combinations, deploys, pod log counts |
| `tests/e2e/suite.py` | HTTP and browser checks for one combination |
| `tests/e2e/report.py` | HTML comparison, load-balancing check, report, table |
| `tests/e2e/requirements.txt` | pinned Python packages |
| `rust/crates/october-rs/src/framework/pages.rs` | access log line |

## 5. Error Handling

A failed deploy stops the run; a failed check is recorded with its request and response and the
run continues; `report.py` exits 1 when any check failed or a combination is missing.

## 6. Data Model

None.

## 7. Testing Strategy

Dry run of `suite.py` against a local October RS (`E2E_BASE`, `E2E_HOST`, `E2E_NO_DB`, `E2E_CHROME`):
statuses, validation, flash, CSRF, console, axe and the browser flow pass. `report.py` on six
synthetic combinations: an HTML difference and an idle pod are reported. Access log: one line per
request, none for a `kube-probe/` user agent.
