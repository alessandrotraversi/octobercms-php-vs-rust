# Spec: Components

## 1. Technical Overview

F07 adds October components: declarations in the settings section, properties resolved per request
(`{{ :param }}`), a run step before rendering that loads data, and `{% component %}` rendering with
theme overrides. Three components: `blogPosts`, `blogPost`, `contactForm` (its handler is F08).
Parity: `docs/product/parity/components.md`. Design: ADR 0009 (amended).

## 2. Architecture Impact

- New module `october_rs::component` (no Laravel Rust imports): `Component` trait, `Registry`,
  `Declaration`, `instantiate` (validation and resolution), `check` (startup), `store::{PostStore,
  MemoryStore, Post}`, and the three components.
- `render::Engine::reply` is async: route → `prepare` (page, layout, component instances) → `run`
  (components) → `render`. `ComponentObject` is `__SELF__`. The loader serves embedded default markup
  as `components/<name>/default.htm`.
- `template::date` and the Twig `|date` filter.
- Framework: `framework::store::DbStore` (Laravel Rust `db::query!`), the fallback handler awaits
  `Engine::reply(path, &DbStore)`; startup prints component declaration problems.
- MiniJinja `serde` feature (component variables come from `serde_json`).
- `shared/component-markup/` holds the default markup used by both editions.

## 3. Technical Decisions

- Boxed futures in the trait; outcomes are `Vars` or `NotFound`.
- `blogPosts` pagination links use the page's own URL and the parameter named in `pageNumber`;
  page 1 drops the parameter (`/blog`).
- Dates are UTC; `published_at` is exposed as `YYYY-MM-DD HH:MM:SS`.

### Assumptions (decisions taken without an interview; review and override if needed)

- Property overrides in `{% component %}` affect the markup, not the data already loaded.
- Layout components run; the page wins on an alias clash.
- Invalid URL-sourced property values fall back to the default rather than failing.

## 4. Component Overview

| Component | Responsibility |
| --- | --- |
| `component::Registry` | known components |
| `component::instantiate` | bind and validate a declaration |
| `component::blog_posts` / `blog_post` / `contact_form` | the demo components |
| `render::Engine::{prepare, run, render}` | request flow |
| `framework::store::DbStore` | database access |

## 5. Interfaces and Error Handling

- `pages/blog.htm:5: postsPerPage must be an integer from 1 to 50, found `51``
- `pages/home.htm:3: unknown component `blogArchive` (available: blogPosts, blogPost, contactForm, resources)`
- `component "ghost" is not declared on this page or its layout (from pages/home.htm:3)`
- `component "posts" failed: <reason> (from pages/home.htm:3)`

## 6. Data Model

Reads `demo_posts` (F01). No changes.

## 7. Testing Strategy

- Unit: declarations, parameter references, validation messages, `|date`.
- Engine (memory store): pagination pages 1–4, post and unknown slug, override and page variables,
  invalid properties, layout components.
- Integration (SQLite, migrated and seeded): the same flows over HTTP plus the startup message.
