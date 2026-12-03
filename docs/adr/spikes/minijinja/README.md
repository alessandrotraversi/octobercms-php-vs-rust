# Spike — MiniJinja 3.1 for October Twig translation (ADR 0006, design-doc Q4)

- Date: 2026-12-03 · MiniJinja 3.1.0 (`builtins` feature) · Rust 1.97 · run in a Linux container
- Code: `main.rs`, `Cargo.toml` · Output: `output.txt`
- Reproduce: copy both files into a new crate (`cargo new mj`), then `cargo run`.

## Results

| # | Question | Result |
| --- | --- | --- |
| A | Does a filter used as `{% filter __put("x") %}…{% endfilter %}` reach render-local state? | **Yes.** A filter taking `&mut State` can call `state.get_or_insert_extension(RenderCtx)`. Works inside `if`, inside `for`, inside another filter block, and inside a template pulled in with `{% include %}`. |
| B | Can the host read that state after rendering the page, to feed the layout? | **Yes.** `template.render_captured(ctx)` returns the output and the `State`; `captured.state().get_extension::<RenderCtx>()` gives the collected placeholders. |
| C | Is there a `\|items` filter for map iteration? | **Yes.** `{% for k, v in m\|items %}` iterates key/value pairs. |
| D | Custom `empty` test and `raw` filter? | **Yes.** `env.add_test("empty", …)` makes `is empty` / `is not empty` work; a `raw` filter returning `Value::from_safe_string` outputs unescaped HTML. |
| E | Does state survive a nested render started from a Rust function (`env.get_template(..).render(..)`)? | **No.** The nested render gets a fresh `State`; a `{% put %}` inside it is lost. |
| F | Can output formatting match Twig? | **Yes, with a custom formatter.** By default MiniJinja prints booleans as `True`/`False` and escapes `/` as `&#x2f;`. Twig prints `1`/empty and escapes only `& < > " '` (`'` as `&#039;`). `env.set_formatter(…)` reproduces Twig's behavior (verified in the output). |

## Consequences for ADR 0006 and later specs

1. `{% put %}` → filter block with a render-local extension: **confirmed**, no fallback needed.
2. Partials, content blocks and component markup must render **inside the same MiniJinja state**, through
   `{% include %}` (a template name computed by an October RS function) wrapped in `{% with %}` for the
   passed variables. Rendering them from a Rust function with a nested `render()` would drop `{% put %}`
   and asset registrations (result E). ADR 0006's mapping table is updated accordingly.
3. October RS installs a **Twig-compatible formatter** (booleans, escaping set). The exact Twig output
   for booleans, `null`, floats and escaping must still be confirmed by October v4 captures
   (`docs/product/parity/twig-tags.md`), because these differences change every page's HTML.
4. The layout render reads placeholders collected during the page render (result B) and receives them
   in its context; no shared mutable object across renders is needed.
