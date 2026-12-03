# Parity: theme file format

How October CMS v4 lays out a theme folder and splits a template file. Every case comes from the
public documentation (ADR 0002: no October source code). `OBSERVED` cases need a capture from a local
October v4 install (`./scripts/v4.sh`), done in F06.

Docs root: https://docs.octobercms.com/4.x/ — pages used: `cms/themes/themes.html` (theme structure),
`cms/themes/pages.html`, `cms/themes/layouts.html`, `cms/themes/partials.html`,
`cms/themes/content.html`, `cms/themes/components.html`.

## Folder layout

### PAR-FILE-01 — template folders and extensions
Source: docs, Theme structure
Input: theme with `layouts/`, `pages/`, `partials/`, `content/`, `assets/`
Expected: layouts, pages and partials are `.htm` files; content files are `.htm`, `.md` or `.txt`;
`assets/` holds static files served as they are.

### PAR-FILE-02 — subdirectory depth
Source: docs, Theme structure ("subdirectories … up to 5 levels")
Input: `pages/a/b/c/d/e/page.htm` (5 folders) and `pages/a/b/c/d/e/f/page.htm` (6)
Expected: the first loads; the second is not a template. Assets have no depth limit.

### PAR-FILE-03 — template names are paths relative to their folder
Source: docs, Partials ("referred to by path, e.g. `blog/sidebar`")
Input: `partials/blog/sidebar.htm`
Expected: name `blog/sidebar` (extension optional, `.htm` default).

## Sections

### PAR-FILE-10 — one section
Source: docs, Theme structure ("sections separated by `==`")
Input: a file with no `==` line
Expected: the whole file is markup; no settings, no code.

### PAR-FILE-11 — two sections
Source: docs, Theme structure
Input: `url = "/"` `==` `<h1>Home</h1>`
Expected: first section is the INI settings, second is markup.

### PAR-FILE-12 — three sections
Source: docs, Theme structure and Pages ("PHP code section")
Input: settings `==` `<?php function onStart() {} ?>` `==` markup
Expected: settings, code, markup. The `<?php`/`?>` tags are optional. October RS records the code
section (line range, function names) and never executes it (ADR 0011).

### PAR-FILE-13 — separator line
Source: docs, Theme structure
Expected: a separator is a line made of `==` only. October RS also accepts trailing spaces and CRLF
endings; an indented `==` is markup. Only the first two separators split; any later `==` line is markup.
Status: the trailing-space/CRLF tolerance is UNVERIFIED (to capture in F06).

## Settings (INI)

### PAR-FILE-20 — key/value pairs
Source: docs, Pages ("configuration section … INI format")
Input: `url = "/blog/:page?1"`, `title = Blog`, `layout = default`
Expected: quoted and unquoted values; quoted values may contain `=` and `;`.

### PAR-FILE-21 — component sections
Source: docs, Components ("`[componentName alias]`")
Input: `[blogPosts posts]` followed by `postsPerPage = 10`
Expected: component `blogPosts`, alias `posts`, property `postsPerPage = 10`. Without an alias the
alias is the component name. Class names with backslashes (`[October\Demo\Components\Todo todo]`)
are valid headers.

### PAR-FILE-22 — property values that reference URL parameters
Source: docs, Components ("`{{ :slug }}`")
Input: `slug = {{ :slug }}` (unquoted)
Expected: stored as the text `{{ :slug }}`; resolution happens in F07.

### PAR-FILE-23 — arrays
Source: docs, Layouts/Pages (`key[] = value`) — UNVERIFIED for `key[name]`
Expected: `key[] = a` repeated builds a list; `key[name] = a` builds a map.

### PAR-FILE-24 — comments
Source: INI convention used in the docs examples
Expected: lines starting with `;` or `#` are ignored.

## Errors (October RS behavior, no October counterpart required)

October shows its own error page for broken templates; October RS reports file and line in the
words fixed by the PRD (F02 Error Handling). These are October RS messages, not parity claims.
