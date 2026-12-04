# Demo theme: Brook Street Pianos

Our own October-format theme for the October RS proof of concept (F10). It runs unchanged on October
RS and, with the twin plugin (`php/plugins/octoberrs/demo/`, F06), on October v4.

- Pages, partials and what each one exercises: `docs/design/README.md`.
- Tokens: `docs/design/tokens.md`.
- Components: `blogPosts` (twice, one with a theme override), `blogPost`, `contactForm`.
- `pages/legacy.htm` has a PHP code section on purpose (for `compat:check`) and is not benchmarked.
- Checks: `python3 tests/browser/demo_theme.py <url> <axe.min.js>` and
  `python3 tests/browser/contact_form.py <url>`.
