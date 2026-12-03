# Implementation Plan: Project Foundation and Server

**Prerequisites:**
- Tools from `mise.toml`: Rust 1.99 with clippy and rustfmt, `cargo-deny` (`mise install`)
- `laravel-rust = "=0.1.5"` and `minijinja` 3 from crates.io
- MariaDB from Docker Compose (`mise run services:up`) only for the MariaDB checks (`TEST_MARIADB_URL`)
- Environment: `OCTOBER_RS_PORT`, `OCTOBER_RS_THEME`, `OCTOBER_RS_DATABASE` (scripts), `APP_KEY` (generated on first run)

### Stage 1: Workspace and policy

**1. Cargo workspace** - Create the workspace in `rust/` with the library and binary crates, shared lints and release profile as described in the spec, pinning Laravel Rust exactly with the selected features.

**2. Module skeleton** - Lay out the library modules from the architecture skill, implementing only `framework`, configuration and startup checks, and leaving the future modules as documented placeholders.

**3. Supply-chain policy** - Add the `cargo deny` configuration with the license allow-list and advisory rules from the spec, and make `scripts/gates.sh` pass on the empty workspace.

### Stage 2: Server and configuration

**4. Application builder** - Build the Laravel Rust application inside `framework`, with the placeholder home route, the health route and the startup checks wired before the server binds.

**5. Configuration and startup checks** - Read the theme folder from the environment with its default, and implement the theme, port and database checks with the exact messages and exit code from the spec.

**6. Binary entry point** - Make `october-rs` start the application, expose the framework commands, and turn startup errors into a clean stderr message and exit code 1.

### Stage 3: Data

**7. Migrations** - Add the two demo tables with their indexes, valid on SQLite and MariaDB, compiled into the binary.

**8. Shared seed and seeder** - Write the shared seed file with the 25 posts and the default seeder that resets and reloads the demo data idempotently from it.

### Stage 4: Scripts and documentation

**9. Placeholder theme folder** - Create `themes/demo/` with a short README so the default configuration starts until F10 fills it.

**10. Scripts** - Verify `init.sh`, `stop.sh` and `gates.sh` against the real workspace, adding the `key:generate` step for a missing `APP_KEY`, and adjust them only where implementation shows a gap.

**11. Edition README** - Update `rust/README.md` with build, run, gates and the procedure for upgrading the pinned Laravel Rust version.
