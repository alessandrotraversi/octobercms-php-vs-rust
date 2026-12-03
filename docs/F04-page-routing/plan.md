# Implementation Plan: Page Routing

Branch: `feat/F04-page-routing` (stacked on F03 → F02).

### Stage 1: Patterns and table
- `routing::pattern`, `routing::table` with unit tests.

### Stage 2: Live router and HTTP
- `Router` (recheck, rescan on miss); fallback handler; startup report; `routes` command.

### Stage 3: Tests, docs, gates
- Integration tests, `|page` filter test, release benchmark; parity spec; PRD and ADR 0007
  amendments; gates; eval report; progress file.
