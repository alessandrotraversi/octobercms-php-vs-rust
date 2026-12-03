# 0004 — Hand-written, line-aware parser for `.htm` sections and INI

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, rust-specialist, laravel-specialist

## Context

October template files hold up to three sections separated by lines of `==`: an INI settings section,
a PHP code section and a Twig markup section. One section means markup only; two mean settings and
markup. The settings section uses October's INI flavor: `key = value`, quoted values, component
sections such as `[blogPosts]` or `[blogPosts posts]` (component plus alias), and `key[] = value`
arrays. Every error we report must name the file and line (domain rules in `docs/context/domain.md`).
General-purpose INI crates differ on quoting, duplicate keys and array syntax, and most do not keep
line numbers.

## Decision

1. **Section splitter:** scan lines; a line equal to `==` after trimming trailing whitespace is a
   separator. The exact rules (leading whitespace, `\r\n`, a separator inside markup when there are
   already three sections) follow `docs/product/parity/theme-file-format.md`.
2. **INI parser:** our own small parser in `theme::ini`, producing an ordered list of entries with
   `line` and `column`, grouped into a root section and named component sections. It supports exactly
   the syntax the parity spec lists; anything else is an error with file and line, never a guess.
3. **Output type:** `TemplateFile { kind, path, settings: Settings, code: Option<CodeSection>,
   markup: Markup, markup_first_line }`, where `markup_first_line` lets later stages turn markup line
   numbers into file line numbers.
4. **Values:** kept as strings with their quoting style; typed conversion (integers, booleans,
   `{{ :param }}` references) happens where the value is used (routing, components), so errors there
   can still point at the settings line.
5. **Tests:** fixture tests over every file in `themes/demo/` and `tests/fixtures/theme-file-format/`,
   plus `proptest` round-trips that must never panic.

## Alternatives

- `rust-ini` or `configparser`: fast to adopt; no line numbers, and their edge-case behavior would
  silently differ from October's.
- `serde`-based deserialization into structs: neat for known keys, but component sections with
  arbitrary properties and line-aware errors fight it.

## Consequences

- About 300 lines of parser code we own and test.
- Errors are precise, which `compat:check` and the debug error page depend on.

## Deferred

Theme-level `theme.yaml` settings and form definitions beyond `name` and `description`.
