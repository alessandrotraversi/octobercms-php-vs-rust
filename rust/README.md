# rust/ — the Rust edition (October RS)

Cargo workspace for October RS on Laravel Rust (ADR 0003, ADR 0016, ADR 0021).

```
rust/
  Cargo.toml            workspace (edition 2024, rust-version 1.99, shared lints)
  Cargo.lock            committed
  clippy.toml           unwrap/expect/panic allowed in tests only
  deny.toml             cargo-deny policy
  crates/october-rs/        library: config, startup checks, framework adapter, future modules
    src/framework/          the only code that uses Laravel Rust, incl. database/migrations and seeders
  crates/october-rs-cli/    binary `october-rs`
```

## Run

| Task | Command (repository root) |
| --- | --- |
| Build, migrate, seed, serve | `./scripts/init.sh` (port `OCTOBER_RS_PORT`, default 8080) |
| Stop / stop and delete SQLite | `./scripts/stop.sh` / `./scripts/stop.sh --clean` |
| Quality gates | `./scripts/gates.sh` |
| Local MariaDB for tests | `mise run services:up`, then `TEST_MARIADB_URL` from `.env` |

The binary is a Laravel Rust application: `october-rs` (or `october-rs serve`) serves HTTP after the
startup checks; `october-rs migrate --force`, `october-rs db:seed --force` and `october-rs key:generate`
are the framework's commands. It reads `DATABASE_URL`, `APP_KEY`, `APP_ENV`, `APP_URL`, `SERVER_HOST`,
`SERVER_PORT` and `OCTOBER_RS_THEME` (ADR 0021).

## Toolchain

Rust comes from the root `mise.toml` (1.99). Laravel Rust 0.1.5 also builds with 1.97 using
`cargo --ignore-rust-version`; the declared minimum stays 1.99.

## Upgrading Laravel Rust

The dependency is pinned exactly (`=0.1.5`). To upgrade: change the pin in
`crates/october-rs/Cargo.toml`, run `cargo update -p laravel-rust`, re-check the facts in ADR 0021
against the new sources and guides, fix only `src/framework/`, then run `./scripts/gates.sh`.
