# Product

## Vision

October RS reimplements October CMS on Laravel Rust so that existing October themes run on a Rust
runtime unchanged. This repository is a proof of concept, built to be shown to the October CMS team
together with a written proposal (https://claude.ai/artifact/QnD3L31i3MVQqygMTLENd9).

## The question

Can an October CMS theme run on Laravel Rust without its author rewriting it?

Every feature is ranked by how much closer it brings us to answering that question.

## Audience

- **Primary: the October CMS team.** They decide whether October RS goes further. They care about a
  sustainable license business, a healthy Marketplace and partner growth.
- **Secondary (later): October theme authors and agencies.** PHP/Laravel developers who build client
  sites. Most do not write Rust and should not have to.

## In scope (PoC)

1. **Theme loader.** October `.htm` files (INI settings section, code section, markup section split by
   `==`); layouts, pages, partials and content read from the theme folder at runtime, no rebuild on edit.
2. **Page routing.** A page's `url = "/blog/:slug"` becomes a Laravel Rust route, parameters included.
3. **Template translation.** October Twig tags (`{% partial %}`, `{% component %}`,
   `{% placeholder %}`, `{% put %}`, `{% framework %}`, `{% styles %}`, `{% scripts %}`, `{% flash %}`)
   and filters (`|page`, `|theme`, `|media`) mapped onto MiniJinja. Highest risk: do it first.
4. **One component and one AJAX handler.** A blog post list component reading SQLite, and an AJAX
   handler (`data-request="onSubmit"`) using October's AJAX wire protocol.
5. **`compat:check` CLI.** Reports what in a theme does not port and why. PHP code sections such as
   `function onStart()` cannot run and must be flagged clearly, with file and line.
6. **Reproducible benchmark.** Same theme and database on October v4 and October RS, same machine,
   measured with `oha`.

## Out of scope (PoC)

| Cut | Why |
| --- | --- |
| Backend / admin | Does not help answer the theme question; large surface. |
| Tailor | Content modelling is a second question, after rendering is proven. |
| Plugins | Needs the plugin model (compiled crates + WASM tier) designed first; sketched in an ADR only. |
| Marketplace | Business integration; belongs to the conversation with the October team. |
| Running PHP code sections | Impossible by design; `compat:check` reports them instead. |

## Deliverables

- Private repository with a README.
- A 2-minute demo video.
- A benchmark results page (hardware, theme, database and exact commands published).

## Success looks like

- `themes/demo/` renders on October RS with output matching October v4 for every reference fixture
  (after the normalizations listed in `docs/qa/test-plan.md`).
- `compat:check` on `themes/demo/` and on the official demo theme (privately) produces a report a
  theme author understands without reading Rust.
- The benchmark can be reproduced from `benchmarks/README.md` alone.
