# Domain — October CMS vocabulary

Use these terms exactly in PRD, stories, specs and contracts. Behavior details and their sources
live in `docs/product/parity/` (see the `october-parity` skill); this file is the glossary.

## Glossary

| Term | Meaning in this project |
| --- | --- |
| Theme | A folder under `themes/` holding layouts, pages, partials, content and assets. |
| Template file | An `.htm` file with up to three sections separated by `==`: INI settings, PHP code, Twig markup. With one section it is markup only; with two, settings + markup. |
| Settings section | INI at the top of a template: `url`, `layout`, `title`, `description`, component declarations (`[blogPosts]`) and their properties. |
| Code section | PHP (`function onStart()`, `onInit`, `onEnd`, handler functions). **Never executed by October RS**; `compat:check` reports it. |
| Markup section | Twig. October RS translates it to MiniJinja. |
| Layout | Wraps pages; renders the page body with `{% page %}`. |
| Page | Has a `url` and optionally a `layout`. URL parameters: `:slug`, optional `:slug?`, default `:page?1`, regex `:id|^[0-9]+$`. |
| Partial | Reusable markup in `partials/`, rendered with `{% partial "name" var=value %}`. |
| Content block | Static file in `content/` (`.htm`, `.md`, `.txt`), rendered with `{% content "name" %}`. |
| Placeholder | A named slot in a layout (`{% placeholder name %}`) filled by a page with `{% put name %}…{% endput %}`. |
| Component | A reusable unit declared in a template's settings section with an alias and properties, rendered with `{% component "alias" %}`; may expose page variables and AJAX handlers. |
| AJAX handler | A server function named `on<Something>` invoked from the browser via `data-request="onSomething"`, returning partial updates, redirects, flash messages or data. |
| AJAX framework | October's client library and wire protocol (Larajax since v4.1), injected by `{% framework %}`. |
| Flash message | One-request message rendered by `{% flash %}`. |
| `|page` / `|theme` / `|media` | Filters producing a page URL by page name (+ params), a theme asset URL, and a media library URL. |
| `this.param` / `this.page` / `this.layout` / `this.theme` | October template globals. |

## Rules the PoC relies on

- A theme author never edits files to run on October RS; anything that cannot run is reported by
  `compat:check`, not silently dropped.
- Editing a theme file takes effect on the next request without rebuilding or restarting.
- Unknown tags, filters or components fail with the theme file and line, never with a blank page.
- Routing conflicts (two pages with the same URL pattern) are detected at load time and reported.

## Status of these definitions

Every behavior above must be confirmed against the October v4 docs or a local capture before it
becomes a contract item. The laravel-specialist marks each case in `docs/product/parity/` as
documented, `OBSERVED (October vX.Y.Z)` or `UNVERIFIED`.
