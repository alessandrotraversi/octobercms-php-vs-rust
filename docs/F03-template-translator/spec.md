# Spec: Template Translator

## 1. Technical Overview

F03 turns the markup section of an October template into MiniJinja source that F05 renders. It is a
pure function, `template::translate(markup, first_line) -> Translation { source, diagnostics, map }`,
plus the Twig compatibility layer `template::twig::configure(&mut Environment)`. Behavior to match:
`docs/product/parity/twig-tags.md`. Mapping: ADR 0006 (amended for F03).

## 2. Architecture Impact

- New module `october_rs::template` (no Laravel Rust imports):
  - `lexer` — text, `{{ }}`, `{% %}`, `{# #}`, raw regions; strings and brackets inside delimiters.
  - `expr` — expression tokens, `key=value` argument lists, hash-key quoting, `null` → `none`, and
    notes for Twig-only operators.
  - `translate` — the October tag mapping with a stack for block tags (`put`, `placeholder … default`,
    `flash`, `partial … body`), line preservation and whitespace-control markers.
  - `twig` — `raw`, `empty`, `__pairs`, Twig output formatter.
  - `mod` — `Translation`, `Diagnostic`, `Status`, `SourceMap`, `translate_file`.
- Framework adapter: `template:translate <file>` console command.
- MiniJinja gains the `preserve_order` feature (map literals keep insertion order, as PHP arrays).

## 3. Technical Decisions

- Line preservation: a replacement gets the original tag's newline count, inserted before its last
  closing delimiter; whitespace-control markers move to the first and last generated delimiters.
- Errors: `Translation::describe_error(file, &minijinja::Error)` → `file:line: detail` using the
  1:1 line mapping; `original_position` maps columns through the segment map (inside a rewritten
  tag, to the tag's start).
- Unsupported constructs are left as written and reported; nothing is dropped.
- `__SELF__` is bound by `{% component %}` and is the one `__` name a theme may use.

### Assumptions (decisions taken without an interview; review and override if needed)

- `{% put scripts once %}` means "only the first put of that name in a render"; to confirm in F06.
- The ternary `? :` and `??` are reported, not translated, in this feature (next candidates).
- Content files are refused by `template:translate` (they are not Twig).

## 4. Component Overview

| Component | Responsibility |
| --- | --- |
| `template::translate` | markup → `Translation` |
| `template::translate_file` | theme file → markup section → `Translation` |
| `template::twig::configure` | Twig filters, tests and formatter on a MiniJinja environment |
| `framework::commands::template_translate` | console command |

## 5. Interfaces and Error Handling

- `october-rs template:translate <file>`: prints the translated source, then
  `--- diagnostics (N) ---` and one line per diagnostic: `<path>:<line>:<column>: <status> <construct>: <reason>`;
  exit 0. Unreadable files, files outside a theme and content files: message on stderr, exit 1.
- Diagnostic statuses: `supported-with-rewrite`, `unsupported` (the `compat:check` vocabulary).

## 6. Data Model

None.

## 7. Testing Strategy

- Unit tests (lexer, expr, translate, twig): each mapping row, dialect rewrites, untouched regions,
  diagnostics, source map.
- Render tests (`tests/template_render.rs`): translated templates compile and render with a stub
  October runtime; error positions map to the original file line.
- Property tests (`tests/template_props.rs`, 3,000 cases each): line count preserved, diagnostics
  inside the file, source map and translator never panic.
- Throughput test (release only): 1 MB translated in under 50 ms.
