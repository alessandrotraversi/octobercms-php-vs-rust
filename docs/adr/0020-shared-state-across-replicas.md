# 0020 — Sessions, CSRF and flash messages work across replicas

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, security-specialist

## Context

With 2 or 3 pods behind Traefik's round-robin load balancing, consecutive requests from one browser
land on different pods. October's AJAX requests carry a CSRF token tied to the session, and flash
messages survive one redirect through the session. Per-pod file sessions or per-pod in-memory state
would break the contact form intermittently, which would look like a runtime bug in the E2E tests.

## Decision

1. **No sticky sessions.** The load balancer stays round-robin; correctness must not depend on affinity.
2. **October v4:** session driver `database` on MariaDB and one `APP_KEY` shared by all pods (Secret).
3. **October RS:** Laravel Rust's `cookie` session driver (its default, encrypted with `APP_KEY`), one
   `APP_KEY` shared by all pods (Secret); CSRF tokens and flash messages live in that session. Decided
   in ADR 0021 after checking Laravel Rust 0.1.5.
4. **No other per-pod state** affects responses: the theme is baked into the image (read-only),
   template caches are per pod and only hold derived data.
5. The E2E suite submits the contact form many times at 2 and 3 replicas and requires 100% success.

## Alternatives

- Sticky sessions in Traefik: hides the problem and skews the load spread in the benchmark.
- Redis for sessions: one more service; MariaDB is already there.

## Consequences

- The native development mode can keep SQLite-backed or cookie sessions; the code path is the same.

## Deferred

Redis-backed sessions and caches.
