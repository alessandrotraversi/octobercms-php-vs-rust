# Implementation Plan: Template Translator

Branch: `feat/F03-template-translator` (stacked on `feat/F02-theme-loader` for `template:translate`).
Load `october-rs-arch` and `october-parity` before coding.

### Stage 1: Parity and decisions
- `docs/product/parity/twig-tags.md`; ADR 0006 amendment; design-doc function list.

### Stage 2: Lexer and expressions
- `template::lexer`, `template::expr` with unit tests.

### Stage 3: Translation and Twig layer
- `template::translate`, `template::twig`, source map and error description; render and property tests.

### Stage 4: Command, gates, evaluation
- `template:translate`; CLI tests; release timing; `./scripts/gates.sh`; eval report; progress file.
