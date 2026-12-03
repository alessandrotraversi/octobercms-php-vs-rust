# Implementation Plan: Theme Loader

Branch: `feat/F02-theme-loader`. Load `october-rs-arch` before coding.

### Stage 1: Parsers
- `theme::ini`, `theme::file` with unit tests; property tests for both.

### Stage 2: Paths and the theme cache
- `theme::path` (resolve, percent-decode), `Theme` with recheck/relist timing, scan, limits; unit tests.

### Stage 3: Framework and CLI
- Asset route and handler, `theme:inspect` command, theme loading in `serve`; integration tests.

### Stage 4: Documentation and gates
- Parity spec `docs/product/parity/theme-file-format.md`; PRD AC rewording; `./scripts/gates.sh`;
  eval report; `docs/prd_progress.json`.
