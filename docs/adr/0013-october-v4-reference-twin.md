# 0013 — Our own October v4 plugin mirrors the demo components

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, laravel-specialist, qa-engineer

## Context

Golden-output tests compare October RS with output captured from October v4 (`october-parity` skill).
Pages with components can only render on October v4 if October v4 has components with the same names,
properties, variables and markup. The benchmark also needs the same theme to run on both. October's
own blog plugins differ from our components and their code cannot be used as a model (ADR 0002).

## Decision

1. Write a small October v4 plugin, `OctoberRs.Demo`, in `php/plugins/octoberrs/demo/` (ADR 0016), linked into the October v4 install, providing
   `blogPosts`, `blogPost` and `contactForm` with exactly the properties, variables, handler names and
   validation rules specified for F07 and F08.
2. It is written from October's public plugin documentation only, and reads the same SQLite tables
   (`demo_posts`, `demo_messages`) through October's database layer.
3. Default markup files live once, in `shared/component-markup/`, and a script copies them into both the Rust
   crate (embedded) and the plugin; CI fails if they differ.
4. The plugin is never published to the Marketplace and is installed locally by following
   `php/README.md`.

## Alternatives

- Compare only component-free pages: leaves components and AJAX without evidence.
- Use an existing Marketplace blog plugin on October v4: different markup and data model, and a
  licensing question of its own.

## Consequences

- A small amount of PHP in the repository, clearly marked as our own reference code.
- Fixtures for components and AJAX become possible, and the benchmark compares like with like.

## Deferred

Nothing.
