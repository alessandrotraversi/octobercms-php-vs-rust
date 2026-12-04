# Parity: page rendering

Sources: https://docs.octobercms.com/4.x/cms/themes/layouts.html, `pages.html`, `partials.html`,
`content.html`, and `markup/` pages for `page`, `placeholder`, `put`, `|page`, `|theme`, `|media`,
`this`. Fixtures `tests/fixtures/rendering/<case>/` are captured in F06; until then cases are checked
by `october-rs-cli/tests/render.rs`.

### PAR-RENDER-01 — layout with `{% page %}`
Source: docs · Expected: the page renders inside the layout at `{% page %}`. A page without `layout`
renders alone.

### PAR-RENDER-02 — placeholders with and without `{% put %}`
Source: docs · Expected: put blocks fill the layout's placeholder; the `default` block shows when
nothing was put; puts render where the placeholder is, not where they were written.

### PAR-RENDER-03 — partials with variables; nested partials
Source: docs · Expected: variables passed by keyword; partials see the parent's variables.

### PAR-RENDER-04 — content `.htm`, `.md`, `.txt`
Source: docs · Expected: `.htm` as HTML, `.md` converted, `.txt` escaped; `{name}` replaced by the
variables passed (escaping of variable values UNVERIFIED).

OBSERVED (October v4.4.15, `tests/fixtures/rendering/about/`): Markdown content is printed without a
trailing newline.

### PAR-RENDER-05 — `|page`, `|theme`, `|media`
Source: docs · Expected: absolute URLs from the app URL; `|page` reuses current parameters;
`|theme` → `<app>/themes/<theme>/<path>`; `|media` → `<app>/storage/app/media/<path>` (the media
folder path UNVERIFIED for v4).

### PAR-RENDER-06 — `this.*`
Source: docs · Expected: `this.page` (settings incl. `title`, `url`, `id`), `this.param`,
`this.layout`, `this.theme`, `this.environment`. The exact form of `this.page.id` is UNVERIFIED.

### PAR-RENDER-07 — whitespace
Source: Twig docs ("the first newline after a template tag is removed") · Expected: identical
output whitespace, including after October tags.

### PAR-RENDER-08 — escaping
Source: Twig docs · Expected: `{{ '<script>' }}` → `&lt;script&gt;`; `|raw` prints as is.
