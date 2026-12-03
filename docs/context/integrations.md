# Integrations

October RS has **no external services** in the PoC. Tests never touch the network.

## October CMS v4 (reference system, local only)

- Purpose: capture reference fixtures (`tests/fixtures/`) and run the comparison benchmark.
- Runs on the developer's machine only. Never probe octobercms.com or any third-party site.
- Credentials in the git-ignored `.env` (names in `.env.example`): `OCTOBER_LICENSE_KEY` (project license,
  asked by `php artisan october:install`), `OCTOBER_API_KEY` and `OCTOBER_API_SECRET` (October account API
  credentials; not used by any PoC feature yet). Never print, log or commit their values.
- Location: `php/october/` (`OCTOBER_V4_PATH`).
- The official October demo theme may be installed there for private testing; never commit it or
  output captured from it.

## Laravel Rust documentation

- Read-only, via https://laravel.com/rust/docs, docs.rs, or the `context7` MCP. Used to verify APIs
  before use; not a runtime dependency.
