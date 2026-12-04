# compat:check corpus

Each case is a small theme of our own (`theme/`) and the findings `october-rs compat:check` must
report for it (`expected-report.json`, the schema in the `october-parity` skill:
`file`, `line`, `construct`, `status`, `reason`). `rust/crates/october-rs/tests/compat_corpus.rs`
checks every case.

| Case | What it covers |
| --- | --- |
| `clean` | layout, page, partial, Markdown content: nothing unsupported (exit 0) |
| `php-code` | a PHP code section with `onStart` and `onEnd` |
| `unsupported-markup` | `{% spaceless %}` and an unknown filter (unsupported); `??`, `? :`, `..` (rewritten, F14) |
| `components` | a known component with an alias, an unknown component, a property out of range |
| `routes` | two pages with the same URL shape, a URL without `/` |
| `parse-errors` | a settings line that does not parse next to a valid page |
| `resources` | `[resources]` available; `scss[]`, Twig in `vars`, `headers[Set-Cookie]` unsupported (F14) |

When a finding changes on purpose, update the expected file by hand after reviewing the new
output; do not regenerate it blindly.
