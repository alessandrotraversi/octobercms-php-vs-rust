# Parity: October Twig tags and Twig dialect

What October CMS v4 themes write in their markup, and how October RS must render it. Sources are the
public docs (ADR 0002: no October source code) — https://docs.octobercms.com/4.x/ pages
`markup/tag/partial.html`, `markup/tag/content.html`, `markup/tag/component.html`,
`markup/tag/page.html`, `markup/tag/placeholder.html`, `markup/tag/put.html`,
`markup/tag/framework.html`, `markup/tag/styles.html`, `markup/tag/scripts.html`,
`markup/tag/flash.html`, `markup/tag/verbatim.html`, and the Twig 3 documentation for the shared
dialect. Fixtures (`tests/fixtures/twig-tags/<case>/`) are captured in F06; until then each case is
checked by `rust/crates/october-rs/tests/template_render.rs` with a stub runtime.

## October tags

### PAR-TAG-01 — `{% partial %}` with variables
Source: docs, partial tag
Input: `{% partial "card" title=post.title %}` and `partials/card.htm` = `<h2>{{ title }}</h2>`
Expected: `<h2>…</h2>` with the title escaped; the partial also sees the page's variables.
Also: dynamic names (`{% partial name ~ '-x' %}`), hash values (`items={a: 1}`).

### PAR-TAG-02 — `{% partial %}` with a body
Source: docs, partial tag ("body" form)
Input: `{% partial "card" body %}<i>x</i>{% endpartial %}`; the partial prints `{{ body|raw }}`
Expected: the body markup appears where the partial prints `body`.

### PAR-TAG-03 — `{% content %}`
Source: docs, content tag
Input: `{% content "welcome.htm" name="John" %}`; `content/welcome.htm` = `<p>Hello {name}</p>`
Expected: `<p>Hello John</p>`. Content files use October's `{var}` and `{list}…{/list}` syntax, not
Twig; `.md` is converted to HTML and `.txt` escaped (rendering in F05).

### PAR-TAG-04 — `{% component %}`
Source: docs, component tag
Input: `{% component "posts" postsPerPage=5 %}`
Expected: the component's default markup (or the theme override `partials/posts/default.htm`),
with properties overridden for this render; the markup reaches the component as `__SELF__`.

### PAR-TAG-05 — `{% page %}`
Source: docs, page tag
Expected: in a layout, the rendered page markup.

### PAR-TAG-06 — `{% placeholder %}`
Source: docs, placeholder tag
Input: `{% placeholder sidebar %}`, `{% placeholder sidebar default %}<p>d</p>{% endplaceholder %}`,
`{% placeholder name title="…" type="html" %}`
Expected: the content put into `sidebar`; the default block only when nothing was put. `title` and
`type` describe the placeholder for editors and do not change the output.

### PAR-TAG-07 — `{% put %}`
Source: docs, put tag
Input: `{% put sidebar %}…{% endput %}` (appends), `{% put sidebar replace %}` (replaces),
`{% put scripts once %}` (only the first put of that name in a render), `{% put activeNav = 'home' %}`
(sets a value)
Expected: the layout's placeholder shows the result; the `put` itself prints nothing.
`{% default %}` inside `put` (re-insert the placeholder's default) is not supported yet.

### PAR-TAG-08 — `{% framework %}`, `{% styles %}`, `{% scripts %}`, `{% meta %}`
Source: docs, framework/styles/scripts tags
Expected: the AJAX framework script tag(s) (`extras` adds the extras build); the styles and scripts
added by components and `{% put styles/scripts %}`. Exact markup comes from F06/F08 captures.

### PAR-TAG-09 — `{% flash %}`
Source: docs, flash tag
Input: `{% flash %}<p class="{{ type }}">{{ message }}</p>{% endflash %}`, `{% flash success %}…`
Expected: the block once per flash message, with `type` and `message`; the typed form filters.

### PAR-TAG-10 — `{% verbatim %}`
Source: Twig docs
Expected: the body is printed as written, tags included.

## Twig dialect

### PAR-TWIG-01 — `for key, value in`
Source: Twig docs (`for`)
Expected: maps iterate as `key, value` in insertion order; lists as `index, value` from 0; `null`
iterates nothing (the `else` block runs).

### PAR-TWIG-02 — `is empty` / `is not empty`
Source: Twig docs (`empty` test)
Expected: empty for `null`, `false`, `''`, `[]`; not empty for `0` and `'0'`.

### PAR-TWIG-03 — `|raw` and escaping
Source: Twig docs (`raw`, `escape`) — UNVERIFIED for the exact entity of `'`
Expected: `|raw` prints unescaped; escaping covers `& < > " '` with `'` → `&#039;`.

### PAR-TWIG-04 — printing scalars
Source: Twig docs (PHP string conversion) — UNVERIFIED
Expected: `true` → `1`, `false` and `null` → empty, `2.0` → `2`.

### PAR-TWIG-05 — `elseif`, hash literals, `null`, `autoescape`
Source: Twig docs
Expected: same results as in Twig (translated to `elif`, quoted keys, `none`, `autoescape true`).

### PAR-TWIG-06 — not translated yet
Source: Twig docs
Constructs: `starts with`, `ends with`, `matches`, `"#{…}"` interpolation,
`{% spaceless %}`, `{% apply %}`, `{% embed %}`, `{% cache %}`, `{% props %}`,
`{% ajaxPartial %}` (F08), `include … with`/`only`.
Expected (October RS): an `unsupported` diagnostic with line and reason; the text is left as it is.

### PAR-TWIG-07 — conditional, null-coalescing and range operators (F14)
Source: Twig 3 docs ("Twig for Template Designers", operators) · Expected: `c ? a : b`, `c ? a`
(empty when false), `a ?: b`, `a ?? b` (no error when a parent is undefined, as with
`strict_variables` off), `a..b` (inclusive). Precedence: `? :`/`?:` loosest and right-associative;
`??` and `..` bind to single postfix chains. October RS: `supported-with-rewrite` findings.
UNVERIFIED against an October v4 capture (no fixture yet).

### PAR-TWIG-08 — `{% do %}` (F14)
Source: Twig docs · Expected: evaluates the expression, prints nothing. October RS: passed to
MiniJinja unchanged.
