# October's own demo theme (v4) through `compat:check`

The October v4 demo theme comes with a licensed October install (`php/october/themes/october-demo`
on the Mac mini). It was checked on 2026-12-04 in a private copy of its templates (assets and
`node_modules` left out), **never committed** (AGENTS.md). This file holds counts and construct names
only.

## Result

`108 unsupported, 128 rewritten, 25 supported in 73 files` (exit 2). None of the 22 pages is free of
unsupported findings, so none would render on October RS today. Compare the v1 demo theme
(`docs/qa/official-demo-theme-v1.md`): 2 unsupported, and it renders.

| Unsupported construct | Findings | Files | What it is |
| --- | --- | --- | --- |
| core components | 42 | 24 | Tailor `collection` (14), `section` (7), `global` (1); CMS `resources` (20) |
| ternary `? :` | 32 | 19 | Twig operator; translator gap (ADR 0006) |
| `{% do %}` | 18 | 10 | Twig tag; translator gap |
| filters | 9 | 4 | `|content` (3), `|resize` (2), `|link` (2), `|html_limit` (1), `|md_safe` (1) |
| `{% ajaxPartial %}` | 3 | 3 | AJAX partials (not in F08) |
| PHP code sections | 3 | 3 | `onTest`, `onStart`, `onSubmitContactForm` (ADR 0011) |
| plugin component | 1 | 1 | `demoTodo` from the demo plugin |

## After F14 (same day)

`37 unsupported, 172 rewritten, 45 supported in 73 files`. Operators, `{% do %}` and `resources` now
translate or run. Left: Tailor components (22), `demoTodo` (1), filters `|content` (3), `|resize` (2),
`|link` (2), `|html_limit` (1), `{% ajaxPartial %}` (3), PHP code sections (3).

## What it means

- **The v4 demo theme is a Tailor theme.** Its content (blog, wiki, about) lives in Tailor blueprints
  and is read through the `section`, `collection` and `global` components. The PoC scope
  (`docs/context/product.md`) is classic CMS themes; Tailor is out of scope. This is the main finding
  to state in the proposal: "unchanged theme" holds for classic themes (shown with v1 and our own),
  not yet for Tailor themes.
- **The translator gaps are small and concentrated.** Ternary and `{% do %}` are 50 of the 66
  findings that are not core components. Both are mechanical rewrites.
- **`resources`** (page assets and variables) is a small CMS component that most v4 themes declare;
  supporting it is cheap and unlocks every page's layout.

## Suggested order

1. Translator: ternary `? :`, `?:`, `??`, `{% do %}`.
2. `resources` component and the `|content`, `|link`, `|md_safe`, `|html_limit` filters.
3. Decide with the October team whether Tailor (`section`, `collection`, `global`) belongs in the
   next phase; it needs blueprints and content storage, a feature of its own.
