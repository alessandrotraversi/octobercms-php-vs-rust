# Design reference

Read by `spec-writer`, `implement-feature`, `evaluator`, the staff-designer and the design-critic.

- **Direction (F10):** *Brook Street Pianos*, a small piano tuning and restoration workshop in Leeds.
  The identity comes from the instrument: ebony and paper, the spruce of a soundboard, the red
  bushing cloth and green felt inside the action, brass for small print. One memorable element, a
  keyboard strip under the header; everything else is quiet, left-aligned and set in one serif.
- **Tokens:** `docs/design/tokens.md`.
- **Pages:** see the inventory below.
- **Constraints:** original identity (no October or Laravel brand assets), WCAG 2.2 AA, system fonts
  only, no CSS or JS framework, JavaScript only on the contact page (the Larajax client).
- **Reviews:** `docs/design/reviews/`.
- **Not covered by the reference:** the component default markup in `shared/component-markup/` is
  structural; the theme styles its classes.

## Page inventory

| Page | URL | PoC features exercised |
| --- | --- | --- |
| Home | `/` | layout, nested partials (header → nav → nav link), `blogPosts` with alias and theme override (`partials/latest/default.htm`), `|page`, `|date` |
| About | `/about` | Markdown content block |
| Workshop notes | `/blog/:page?1` | `blogPosts` default markup, pagination from a URL parameter, `{% put sidebar %}` into the layout placeholder |
| Workshop note | `/blog/post/:slug` | `blogPost`, unknown slug → 404 page |
| Book a visit | `/contact` | `contactForm`, AJAX submit, `contact/result` partial, `{% put scripts %}{% framework extras %}` |
| 404 | any unmatched URL | `url = "/404"` page with status 404 |
| Legacy | `/legacy` | PHP code section, the one unsupported file for `compat:check`; excluded from the benchmark |
