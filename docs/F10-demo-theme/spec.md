# Spec: Demo Theme

## 1. Technical Overview

`themes/demo` — *Brook Street Pianos* — is our own October-format theme that exercises every
in-scope feature and is the shared workload for the benchmark (F11) and the E2E suite (F13). Design
direction, tokens and page inventory: `docs/design/`.

## 2. Architecture Impact

- New theme files: one layout, 7 pages (home, about, blog, blog post, contact, 404, legacy),
  6 partials (`site/header` → `site/nav` → `site/nav-link`, `site/footer`, `latest/default` component
  override, `contact/result`), one Markdown content file, `assets/css/site.css`, `assets/images/key.svg`.
- Shared seed (`shared/seed/demo-posts.json`): titles, excerpts and bodies rewritten as workshop
  notes; ids, slugs and dates unchanged.
- Shared component markup: day-month-year dates, "Older notes" / "Newer notes" links.
- Browser checks: `tests/browser/demo_theme.py` (status, console errors, axe-core, screenshots).
- Engine test `tests/demo_theme.rs` (every page, `compat:check` result).

## 3. Technical Decisions

- JavaScript only on `/contact` (`{% put scripts %}{% framework extras %}{% endput %}`).
- Current navigation item from a page setting (`nav = "blog"` → `this.page.nav`); the sidebar
  column from `sidebar = "yes"`.
- axe-core is downloaded for the check (`npm pack axe-core@4`, MPL-2.0), not vendored.

### Assumptions (decisions taken without an interview; review and override if needed)

- The business, copy and prices are invented for the demo.
- The independent design-critic review is still to run; a self-review is recorded.

## 4. Component Overview

| Part | Responsibility |
| --- | --- |
| `layouts/default.htm` | frame, sidebar placeholder, scripts |
| `partials/site/*` | header, nested navigation, footer |
| `partials/latest/default.htm` | theme override of `blogPosts` markup on the home page |
| `pages/legacy.htm` | the deliberately unsupported page |

## 5. Interfaces and Error Handling

Unknown URLs and unknown post slugs render `pages/404.htm` with status 404.

## 6. Data Model

Seed text only (see §2).

## 7. Testing Strategy

Engine test for every page and the compat result; Playwright checks at 1280 px and 390 px with axe
(WCAG 2.0–2.2 A/AA) and console capture; the contact form browser check from F08.
