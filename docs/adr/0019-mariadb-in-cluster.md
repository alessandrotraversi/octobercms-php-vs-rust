# 0019 — MariaDB in the cluster, SQLite for native development

- Status: Accepted
- Date: 2026-12-03
- Deciders: project owner, architect

## Context

With 2 and 3 replicas (ADR 0018), pods need one shared database. SQLite on a shared volume does not
handle concurrent writers across pods (the AJAX contact form writes). The project owner chose
MySQL/MariaDB for the cluster. October CMS v4 supports MariaDB 10.2 or later; Laravel Rust's schema
builder targets PostgreSQL, MySQL, MariaDB and SQLite, with a `database-mysql` Cargo feature.

## Decision

1. **Cluster:** one MariaDB StatefulSet in `octoberbench-db` (server node, local-path volume, headless
   Service, version pinned by image digest). Two databases: `october_v4` (October's own tables plus the
   demo tables used by the twin plugin) and `october_rs` (demo tables and sessions). Credentials are
   generated with `openssl rand` and created as Secrets in the cluster; never written to files.
2. **Native development** keeps SQLite (`OCTOBER_RS_DATABASE`), so the FDD loop needs no database server.
3. **October RS** supports both through Laravel Rust's `database-sqlite` and `database-mysql` features,
   chosen at runtime by Laravel Rust's `DATABASE_URL` (`sqlite://…` or `mysql://…`, ADR 0021). Migrations and the seed
   run on both; tests cover both (MariaDB tests run in the cluster E2E suite).
4. **Same data:** one seed definition (25 posts with fixed slugs and dates) produces identical rows in
   both databases; a seed Job runs it before every benchmark and E2E run.
5. **Twin plugin** (F06) reads the demo tables through October's configured connection, which is MariaDB
   in the cluster and the local install's own database in native captures.

## Alternatives

- PostgreSQL: equally supported by both editions; MariaDB was the project owner's choice.
- One MariaDB per edition: more isolation, but only one edition runs at a time (ADR 0018).

## Consequences

- F01 adds the MySQL driver and a URL-based configuration; F06 targets MariaDB as well.
- Query behavior differences between SQLite and MariaDB (ordering ties, collation) must not leak into
  outputs: ordering always includes a unique tiebreaker (`published_at desc, id desc`).

## Deferred

Database tuning beyond defaults; both editions use the same MariaDB configuration.
