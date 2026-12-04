# 0006 — Line-preserving source translation of October Twig to MiniJinja

- Status: Accepted
- Date: 2026-12-03
- Deciders: architect, rust-specialist, laravel-specialist, security-specialist

## Context

October themes use Twig plus October-specific tags: `{% partial %}`, `{% content %}`,
`{% component %}`, `{% page %}`, `{% placeholder %}`, `{% put %}`, `{% framework %}`, `{% styles %}`,
`{% scripts %}`, `{% flash %}`. MiniJinja (3.1 at the time of writing) implements Jinja syntax and
offers custom filters, functions, tests, filter blocks, call blocks, `{% raw %}`, `{% with %}`, block
`{% set %}`, the `~` operator and render-local storage through `State::get_or_insert_extension`. It has
no documented mechanism for custom tags. Twig and Jinja also differ in small ways: `for key, value in
map`, the `empty` test, `|raw`, `{% verbatim %}`. This is the highest-risk part of the PoC.

## Decision

Translate each markup section **before** MiniJinja parses it, with our own lexer, into plain MiniJinja
syntax that calls October RS functions, filters and tests registered on the environment.

1. **Lexer:** recognizes `{{ }}`, `{% %}`, `{# #}`, whitespace-control markers (`{%-`, `-%}`), string
   literals, and raw regions (`{% verbatim %}` / `{% raw %}`), so text inside strings, comments and
   raw regions is never rewritten.
2. **Line preservation:** a replacement never adds or removes newlines; if a tag spans several lines,
   the replacement keeps the same number of newlines. Line N of the output is line N of the input, so
   MiniJinja errors map back by line directly. A per-line column map is kept for precise columns.
3. **Mapping** (target forms; exact October argument syntax comes from `docs/product/parity/twig-tags.md`):

   | October | MiniJinja output |
   | --- | --- |
   | `{% partial "card" post=post %}` | `{% with post=post %}{% include __partial_template("card") %}{% endwith %}` |
   | `{% content "about.htm" name="John" %}` | `{{ __content("about.htm", {"name": "John"}) }}` — content files are not Twig (October fills `{name}` and `{list}…{/list}`), so a function returns safe HTML |
   | `{% component "posts" perPage=5 %}` | `{% with __SELF__=__component("posts", {"perPage": 5}) %}{% include __component_template("posts") %}{% endwith %}` (`__SELF__` is October's name for the component in its markup) |
   | `{% page %}` | `{{ __page() }}` |
   | `{% placeholder sidebar %}` (also with `title=`/`type=`, which only describe it for editors) | `{{ __placeholder("sidebar") }}` |
   | `{% placeholder sidebar default %}…{% endplaceholder %}` | `{% if __has_placeholder("sidebar") %}{{ __placeholder("sidebar") }}{% else %}…{% endif %}` |
   | `{% put sidebar %}…{% endput %}`, `{% put sidebar replace %}`, `{% put scripts once %}` | `{% filter __put("sidebar") %}…{% endfilter %}`, `__put("sidebar", "replace")`, `__put("scripts", "once")` |
| `{% put activeNav = 'home' %}` | `{{ __put_value("activeNav", 'home') }}` |
| `{% partial "card" body x=1 %}…{% endpartial %}` | `{% set __body0 %}…{% endset %}{% with x=1, body=__body0\|safe %}{% include __partial_template("card") %}{% endwith %}` |
   | `{% framework %}` / `{% framework extras %}` | `{{ __framework() }}` / `{{ __framework("extras") }}` |
   | `{% styles %}` / `{% scripts %}` | `{{ __styles() }}` / `{{ __scripts() }}` |
   | `{% flash %}…{% endflash %}` | `{% for __f in __flash() %}{% with type=__f.type, message=__f.message %}…{% endwith %}{% endfor %}` |
   | `{% flash success %}…{% endflash %}` | same with `__flash("success")` |
   | `{% verbatim %}…{% endverbatim %}` | `{% raw %}…{% endraw %}` |
   | `{% for k, v in map %}` | `{% for k, v in (map)\|__pairs %}` (`__pairs` yields `[key, value]` for maps and `[index, value]` for lists, as Twig) |
| `{% elseif x %}` | `{% elif x %}` |
| `{a: 1}` (unquoted hash keys), `null` | `{"a": 1}`, `none` |
| `{% autoescape 'html' %}` | `{% autoescape true %}` |
   | `x is empty` / `x is not empty` | custom test `empty` registered on the environment (no rewrite) |
   | `\|raw` | custom filter `raw` registered as an alias of `safe` (no rewrite) |
   | `\|page`, `\|theme`, `\|media` | custom filters (no rewrite) |

4. **Partials and component markup render inside the same MiniJinja state** through
   `{% include %}` of a template name resolved by an October RS function: a nested `render()` from Rust gets a
   fresh state and would drop `{% put %}` content (spike result E, `docs/adr/spikes/minijinja/`).
5. **`{% put %}` uses a filter block:** the `__put` filter receives the rendered block, appends it to
   the named placeholder buffer stored in the render-local extension (ADR 0008), and returns an empty
   string. Filter blocks are documented MiniJinja syntax, so this needs no custom tag.
6. **Twig-compatible output:** the environment installs a formatter that prints booleans as Twig does
   (`1` / empty) and escapes only `& < > " '` like Twig's `htmlspecialchars` (spike result F); exact values are
   confirmed by October v4 captures.
7. **Names starting with `__`** are reserved for October RS; a theme using them gets a diagnostic. `__SELF__`
   is the exception: it is October's own name for a component inside its markup.
8. **Diagnostics:** every rewritten construct is reported `supported-with-rewrite`; unknown tags and
   Twig features we do not translate (`{% spaceless %}`, `{% apply %}`, `{% embed %}`, `{% do %}`,
   `{% cache %}`, `{% props %}`, `{% ajaxPartial %}` until F08, `{% default %}` inside `put`, `include … with`,
   and the operators `? :`, `??`, `..`, `starts with`, `ends with`, `matches`, `#{}` interpolation) are
   `unsupported` with line and reason, and their text is left as it is. The translator never drops text.
10. **Twig compatibility layer** (`template::twig::configure`): the `raw` filter, the `empty` test with
   Twig's rules (`0` and `'0'` are not empty), the `__pairs` filter and the output formatter; F05 adds the
   October functions. MiniJinja's `preserve_order` feature keeps map order as PHP arrays do.
9. **Environment:** one MiniJinja `Environment` per theme, autoescape HTML for `.htm`, undefined
   behavior chosen to match October's output for missing variables (set by the parity spec),
   template loader backed by the theme cache (ADR 0005).

## Alternatives

- **Fork MiniJinja to add custom tags:** exact syntax, but a fork to maintain against every
  upstream release; rejected.
- **Tera or another engine:** Tera also lacks custom tags; switching engines buys nothing and breaks
  alignment with Laravel Rust, which uses MiniJinja.
- **Write a Twig engine in Rust:** maximum fidelity, months of work; out of scope for a PoC.
- **Translate at the AST level:** MiniJinja's parser rejects unknown tags before we see an AST, so a
  pre-parse step is needed anyway.

## Consequences

- The translator is a pure, well-tested function; it is also the engine behind `compat:check`.
- Error positions stay correct because line numbers never shift.
- Spike of 2026-12-03 (`docs/adr/spikes/minijinja/`, MiniJinja 3.1.0): `|items` exists; render-local
  extensions are reachable from filters in nested `{% filter %}` blocks and in included templates, and
  readable after the render through `render_captured`; nested renders from Rust lose them, hence the
  `{% include %}` mapping above; default formatting differs from Twig, hence the custom formatter.

## Deferred

`{% cache %}`, `{% macro %}` imports across partials, `{% embed %}`, and the ternary `? :` and `??`
operators (common in themes; next candidates, before F10). Each gets a diagnostic until implemented.

## Amendments

- 2026-12-04 (F05): a tag replaced by a `{{ … }}` output gets a trailing `{##}`, so MiniJinja's
  `trim_blocks` removes the following newline exactly as Twig does after `%}`. `{% partial %}` also
  sets `__depth=__depth|default(0) + 1` and passes it to `__partial_template(name, __depth)`, which
  enforces the 32-level limit.
- 2026-12-03 (F03): content is rendered by a function (content files are not Twig); components bind
  `__SELF__`; `put` modifiers and `put name = value`; partial bodies implemented; `elseif`, hash keys,
  `null`, `autoescape`; `for k, v` uses `__pairs` so lists iterate with indexes as in Twig.
- 2026-12-04 (F14): `? :`, `?:`, `??` and `..` are rewritten on a bracket tree after the token pass
  (`template::operators`), with Twig's precedence; `??` tests every prefix of its left operand.
  `{% do %}` is passed through (MiniJinja 3.1 supports it).
