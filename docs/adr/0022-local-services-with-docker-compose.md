# 0022 — Local services are provisioned with Docker Compose

- Status: Accepted
- Date: 2026-12-03
- Deciders: project owner

## Context

Native development keeps SQLite (ADR 0019), but some work needs real services on the developer's
machine: the MariaDB tests of F01 (`TEST_MARIADB_URL`), the PHP edition's local database, and later
any cache or queue a feature introduces. The project owner asked for these services to be provisioned
with Docker Compose. Languages stay on mise (ADR 0017); the E2E suite and the benchmark stay on the
local k3d cluster (ADR 0018).

## Decision

1. **`compose.yaml` at the repository root** declares every local service. Today: `mariadb`
   (`mariadb:11.8`, port `127.0.0.1:3306`, named volume, health check). New services (Redis for a
   cache, a mail catcher, ...) are added there only when a feature needs them, in the same commit.
2. **Databases** are created on first start by `docker/mariadb/init/01-databases.sql`: `october_rs`,
   `october_v4` and `october_rs_test` (empty, for tests), all owned by the `october` user.
3. **Credentials** come from the git-ignored `.env` (`MARIADB_ROOT_PASSWORD`, `MARIADB_PASSWORD`,
   optional `MARIADB_USER`, `MARIADB_PORT`); Compose refuses to start when a password is missing.
   `.env.example` lists the names. `TEST_MARIADB_URL` is built from the same values.
4. **Commands:** `docker compose up -d --wait` (or `mise run services:up`) and `docker compose down`
   (`mise run services:down`). Ports bind to 127.0.0.1 only.
5. **Engine:** Docker Desktop, the same engine the k3d cluster uses (ADR 0018). Compose services and
   the k3d cluster can run at the same time; the benchmark asks for Compose to be stopped so the
   cluster has the machine to itself.
6. **Versions:** images are pinned by tag in `compose.yaml` and match the cluster's MariaDB image, so a
   test passing locally means the same server version as in the cluster.

## Alternatives

- MariaDB installed with Homebrew: one more machine-level install, harder to reset, version drift.
- Running everything in k3d: heavy for unit and integration tests during the FDD loop.

## Consequences

- Native tests that need MariaDB run after `mise run services:up`; without it they are skipped
  (`TEST_MARIADB_URL` unset) and the skip is reported.

## Deferred

Redis and other services until a feature needs them.
