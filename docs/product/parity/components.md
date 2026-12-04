# Parity: components

Sources: https://docs.octobercms.com/4.x/cms/themes/components.html (declaration, aliases, `{{ :param }}`
values, `{% component %}`, overriding default markup with `partials/<alias>/default.htm`, `__SELF__`).
The three components are our own (ADR 0013); October v4 runs them through the twin plugin (F06), so
their output is ours by definition and the fixtures check that both editions agree.

### PAR-COMP-01 — declaration and alias
Source: docs · Input: `[blogPosts]`, `[blogPosts posts]` · Expected: `{% component "blogPosts" %}` /
`{% component "posts" %}` render the component; `{{ __SELF__ }}` prints the alias.

### PAR-COMP-02 — property from a URL parameter
Source: docs · Input: `pageNumber = "{{ :page }}"` · Expected: the parameter value; a missing
parameter gives the property's default.

### PAR-COMP-03 — default markup and theme override
Source: docs · Expected: without `partials/<alias>/default.htm`, the component's markup; with it, the
theme's file.

### PAR-COMP-04 — page variables
Source: docs (components set page variables in `onRun`) · Expected: `posts`, `pagination`, `post`
usable in page markup.

### PAR-COMP-05 — `blogPosts`
Source: ours (PRD F07) · Expected: 10 per page, newest first (`published_at desc, id desc`); `/blog/3`
→ posts 21–25; `/blog/4` → empty list, `pagination.current` = 4; links `/blog/post/<slug>`;
`postsPerPage` outside 1–50 fails at page load naming file, line and range.

### PAR-COMP-06 — `blogPost`
Source: ours (PRD F07) · Expected: the post by slug; an unknown slug renders the theme's 404 page with
status 404. OBSERVED (October v4.4.15, twin plugin): `tests/fixtures/components/blog-post*/`;
list pages in `tests/fixtures/components/blog-list*/`.

### PAR-COMP-07 — `{% component "alias" prop=value %}`
Source: docs · Expected: the markup sees the overridden property. Whether October re-runs the
component with it is UNVERIFIED (October RS does not).

### PAR-COMP-08 — `|date`
Source: Twig docs · Expected: PHP `date()` formats (`F j, Y`, `M j, Y`, …), default `F j, Y H:i`; UTC
in the PoC.

### PAR-COMP-09 — `[resources]` (F14)
Source: https://docs.octobercms.com/4.x/cms/components/resources.html · Expected: `css[]`, `js[]`,
`module[]` from the theme's `assets/css|js/` appear through `{% styles %}`/`{% scripts %}`, once each
(`module` with `type="module"`); `vars[name]` becomes a page variable (`{{ :param }}` takes the URL
parameter); `headers[Name]` is sent with the response. October bundles `css`/`js` into one combined
file; October RS links each file (divergence). October RS refuses `less[]`/`scss[]`, Twig other than
`{{ :param }}` in `vars`, and the headers listed in threat model T16. Markup UNVERIFIED (no capture).
