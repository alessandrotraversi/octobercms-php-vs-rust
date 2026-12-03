# Spec: Theme Loader

## 1. Technical Overview

F02 reads a theme folder in October's layout and turns each template file into a parsed value that
routing (F04), rendering (F05) and `compat:check` (F09) consume. It also serves `assets/` over HTTP
and adds `october-rs theme:inspect <file>`.

Behavior to match is fixed in `docs/product/parity/theme-file-format.md` (PAR-FILE-*). Error wording
is fixed in the PRD (F02 Error Handling).

## 2. Architecture Impact

- New pure module `october_rs::theme` (no Laravel Rust imports, ADR 0003):
  - `theme::ini` — INI settings parser with line numbers (root keys, `[component alias]` sections,
    `key[]` lists, `key[name]` maps, quoted multi-line values, `;`/`#` comments).
  - `theme::file` — section splitter (1/2/3 sections), code-section metadata (line range, function names).
  - `theme::path` — name resolution inside the theme root: rejects empty, NUL, backslash, `..`,
    absolute names; canonicalizes and requires the result under the canonical root (symlinks out are
    refused); enforces the 5-folder depth for templates.
  - `theme` (mod) — `Kind`, `TemplateFile`, `ThemeError`, `Theme` (cache, page listing, scan, asset lookup).
  - `theme::inspect` — the JSON view printed by `theme:inspect`.
- Framework adapter (`src/framework/`): `theme.rs` (active theme in a `OnceLock`, asset handler),
  `commands.rs` (`theme:inspect`), a route `GET /themes/{theme}/assets/{*path}`, command discovery.
- CLI: `serve` opens and scans the theme once at startup, prints one summary line and one line per
  template error, then starts serving (errors do not stop the server).

## 3. Technical Decisions

- Runtime reload follows ADR 0005: each lookup re-stats the file at most every 250 ms (`recheck`) and
  reparses when the modification time or size changed; the page listing is rebuilt at most every
  second (`relist`). No file watcher (works the same in containers and on macOS).
- Limits: 1 MiB per template (`MAX_FILE_BYTES`), 2,000 template files (`MAX_TEMPLATE_FILES`).
- Code sections are text plus metadata, never executed (ADR 0011).
- Asset requests are percent-decoded once, then resolved with the same path rules as templates
  (without the depth limit). Every refusal that is a traversal attempt is logged at `warn` with target
  `security` and the decoded name; the response is always a plain 404.

### Assumptions (decisions taken without an interview; review and override if needed)

- A separator line tolerates trailing whitespace and CRLF (PAR-FILE-13, UNVERIFIED until F06 capture).
- `theme:inspect` output field names are ours (`kind`, `path`, `name`, `settings`, `components`,
  `code`, `markup`); nothing outside October RS consumes them.
- The PRD AC about HTTP-visible reload was reworded to a library-level check; the HTTP checks moved
  to F04/F05 and the cross-feature criteria (they need routing and rendering).

## 4. Component Overview

| Component | Responsibility |
| --- | --- |
| `theme::ini::parse(text, first_line)` | `Ini { root, sections }` or `IniError { line, message }` |
| `theme::file::parse(text)` | `Sections { settings, code, markup, markup_first_line }` |
| `theme::path::resolve(root, folder, name, max_depth)` | safe `PathBuf` or `PathError` |
| `Theme::open / get / list / pages / scan / asset` | cached access to the theme |
| `framework::theme::asset` | HTTP handler for assets |
| `framework::commands::theme_inspect` | console command |

## 5. Interfaces and Error Handling

- `GET /themes/<active theme name>/assets/<path>` → 200 with the file and a content type from its
  extension; anything else → 404.
- `october-rs theme:inspect <file>` → JSON on stdout, exit 0; on error, the message on stderr, exit 1.
- Messages (exact):
  - `pages/blog.htm:2: expected `key = value` or `[section]`, found `title blog``
  - `partials/card.htm: not valid UTF-8 at byte 812`
  - `pages/huge.htm: 1.4 MB exceeds the 1 MB template limit`

## 6. Data Model

No database changes. In memory: `HashMap<PathBuf, Cached { checked_at, modified, len, result }>`
behind a `Mutex`, and a `PageList { listed_at, pages }`.

## 7. Testing Strategy

- Unit tests per module (41): section splitting, INI forms, path rules, cache invalidation, listing.
- Property tests (`tests/theme_props.rs`, proptest, 2,000 cases each): the parsers never panic and
  error lines stay inside the input.
- Integration tests (`october-rs-cli/tests/theme.rs`): asset serving, traversal attempts incl.
  encoded and symlinked ones, security log line, startup scan line, `theme:inspect` output and errors.
