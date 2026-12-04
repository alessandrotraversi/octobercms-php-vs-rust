# Spec: Twig Coverage for October v4 Themes

## 1. Technical Overview

The private `compat:check` run on October's v4 demo theme (`docs/qa/official-demo-theme-v4.md`) showed
that most unsupported findings outside Tailor were mechanical: Twig's conditional, null-coalescing
and range operators, `{% do %}`, and the `resources` CMS component. F14 adds them so that those
constructs run unchanged.

## 2. Scope

**Included:** `? :`, `? ` (no else), `?:`, `??`, `..`; `{% do %}`; `[resources]` with `css[]`, `js[]`,
`module[]`, `vars[]`, `headers[]`; `|md_safe`.

**Deferred:** Tailor components (`section`, `collection`, `global`), `{% ajaxPartial %}`, filters
`|content`, `|link`, `|resize`, `|html_limit`; `less[]`/`scss[]`; Twig other than `{{ :param }}`
inside `vars`.

## 3. Technical Decisions

1. **Operators are rewritten after the token-level rewrite** (`template::operators`), on a bracket
   tree: commas split arguments and hash entries (a hash key keeps its `:`), `? :`/`?:` are the
   loosest and right-associative, `??` and `..` take single postfix chains as operands (Twig 3
   precedence). Output: `(a if c else b)`, `(a if c else "")`, `(a if a else b)`,
   `(x.y if x is defined and x is not none and x.y is defined and x.y is not none else b)`,
   `range(a, (b) + 1)`. Every prefix of a `??` operand is tested so an undefined parent does not
   raise (Twig with `strict_variables` off). A rewrite that cannot be made (missing operand,
   unbalanced brackets) is an unsupported finding.
2. **`{% do %}`** is a shared tag (MiniJinja 3.1 parses it).
3. **`resources`** is a built-in component. INI arrays reach components as JSON (`key[]` → array,
   `key[name]` → object; new property kinds `List`, `Map`, `Vars`, `Headers`, `Unsupported`).
   Its outcome carries reserved variables (`__resources_styles`, `__resources_scripts`,
   `__resources_headers`); the renderer turns them into `<link>`/`<script>` tags at the start of the
   `styles`/`scripts` placeholders (each tag once) and into response headers. Asset paths are
   relative to `assets/css|js/`; `..`, empty segments and absolute paths are refused.
4. **Headers a theme may not set:** `Set-Cookie`, `Content-Length`, `Transfer-Encoding`,
   `Connection`, `Host`, `X-Request-Id`; names are `[A-Za-z0-9-]`; values without line breaks.
   Checked at page load and by `compat:check` (threat model T16).
5. **`|md_safe`** renders Markdown with raw HTML events turned into text.
6. **Divergence:** October bundles `css`/`js` into one combined asset; October RS links each file.

## 4. Component Overview

| Path | Responsibility |
| --- | --- |
| `template/operators.rs` | operator rewrites |
| `template/expr.rs` | calls them; findings |
| `template/translate.rs` | `do` shared |
| `component/resources.rs` | the component, header rules |
| `component/mod.rs` | JSON for INI arrays; property kinds |
| `render/mod.rs` | asset tags, `Reply.headers` |
| `framework/pages.rs` | sends the headers |
| `render/content.rs`, `render/functions.rs` | `|md_safe` |

## 5. Error Handling

A `resources` property that fails its rule stops the page with the usual located error (file, line,
reason); `compat:check` reports it as unsupported.

## 6. Data Model

None.

## 7. Testing Strategy

Unit: `operators::tests::*`, `expr::tests::twig_only_syntax_is_reported`, `resources::tests`,
`content::tests::markdown_safe_escapes_raw_html`. Render: `template_render.rs::{conditional_null_coalescing_and_do, twig_ranges_include_their_end}`,
`render::tests::resources_inject_assets_vars_and_headers`. Corpus: `tests/fixtures/compat/{unsupported-markup,resources}`.
