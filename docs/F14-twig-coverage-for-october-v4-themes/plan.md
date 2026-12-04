# Implementation Plan: Twig Coverage for October v4 Themes

Branch: `feat/F06-twin-plugin` (continues the October v4 findings; split later if wanted).

### Phase 1: Template

1. **Operators** - rewrite `? :`, `?:`, `??`, `..` in expressions; findings become rewrites.
2. **do** - pass `{% do %}` through.

### Phase 2: Components and filters

3. **INI arrays** - pass list and map properties to components as JSON; new property kinds.
4. **resources** - assets, variables and headers; header rules; renderer and response wiring.
5. **md_safe** - Markdown with escaped HTML.

### Phase 3: Evidence

6. **Corpus and v4 demo** - compat corpus case; rerun on October's v4 demo theme; parity notes; eval.
