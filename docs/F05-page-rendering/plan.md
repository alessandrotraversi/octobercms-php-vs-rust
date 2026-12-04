# Implementation Plan: Page Rendering

Branch: `feat/F05-page-rendering` (stacked on F04 → F03 → F02).

### Stage 1: Translator adjustments
- `{##}` after tag→output replacements; `__depth` in partials; tests updated.

### Stage 2: Render engine
- `render::{Engine, RenderState, functions, content}`; error mapping; debug and production pages.

### Stage 3: HTTP and tests
- Fallback handler; integration tests; routing tests on rendered pages; unit tests.

### Stage 4: Docs and gates
- Parity spec, threat model, ADR 0006/0008 amendments, gates, eval report, progress file.
