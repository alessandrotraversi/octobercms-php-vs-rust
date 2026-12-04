# Implementation Plan: Components

Branch: `feat/F07-components` (stacked on F05).

### Stage 1: Component core
- `component` module, store trait, memory store, `|date`.

### Stage 2: Engine flow
- `prepare` / `run` / `render`, `__SELF__`, embedded markup loader, `__component*` functions.

### Stage 3: Framework
- `DbStore`, async handler, startup check.

### Stage 4: Tests, docs, gates
- Unit, engine and integration tests; parity spec; ADR 0009 amendment; threat model; eval; progress.
