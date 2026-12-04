# Implementation Plan: AJAX Framework

Branch: `feat/F08-ajax-framework` (stacked on F07).

### Stage 1: Client and protocol
- Verify the Larajax license, vendor the client, `THIRD_PARTY.md`; `ajax` module.

### Stage 2: Handlers
- `Component::handle`, `MessageStore`, `contactForm::onSubmit`; `Engine::ajax`.

### Stage 3: HTTP
- Fallback POST dispatch, timeout task, `LimitBody`, client route, `DbStore` inserts, `{% framework %}`.

### Stage 4: Tests, docs, gates
- Engine, integration and browser tests; parity spec; ADR 0010 amendment; threat model; eval.
