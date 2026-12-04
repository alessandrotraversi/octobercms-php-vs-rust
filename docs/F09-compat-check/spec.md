# Spec: compat:check

## 1. Technical Overview

`october-rs compat:check <theme> [--format text|json] [--strict]` lists what in a theme will not run
on October RS, read-only, using the server's own loader, translator, component registry and router
(ADR 0012, amended). Findings use the schema of `tests/fixtures/compat/*/expected-report.json`.

## 2. Architecture Impact

- New module `october_rs::compat`: `check`, `Report` (`summary`, `exit_code`, `to_text`, `to_json`),
  `Finding`.
- `template::filters::KNOWN` and translator diagnostics for unknown filters and arrow functions.
- `template::twig`: Twig `replace`, `slice`, `keys`, `merge`, `nl2br`, `striptags`, `url_encode`,
  `json_encode`, `number_format`; `render`: October `md`, `app`.
- Framework: `compat:check` console command.
- Corpus: `tests/fixtures/compat/` (6 cases).

## 3. Technical Decisions

- Route conflicts and invalid URLs are `unsupported` (exit 2): October's precedence is unverified.
- Findings sorted by status, file, line, construct; text output groups by status then file.
- Exit codes: 0 / 2 (unsupported, or rewritten with `--strict`) / 1 (could not run, bad format).

### Assumptions (decisions taken without an interview; review and override if needed)

- Reason wording is ours and aimed at PHP developers; pm-october should review it.
- Unknown Twig functions (`range()`, `dump()`, …) are not reported yet; filters and tags are.

## 4. Component Overview

| Component | Responsibility |
| --- | --- |
| `compat::check` | aggregate findings |
| `compat::Report` | summary, exit code, output |
| `template::filters` | filter allow-list |
| `framework::commands::compat_check` | CLI |

## 5. Interfaces and Error Handling

- Text: header `compat:check <theme> (<n> files)`, groups "Unsupported: will not run on October RS",
  "Rewritten automatically", "Supported", summary `X unsupported, Y rewritten, Z supported in N files`.
- JSON: `{ "theme", "files", "summary": {unsupported, rewritten, supported, files}, "findings": [...] }`.
- `theme folder not found: <path>` → exit 1.

## 6. Data Model

None (read-only).

## 7. Testing Strategy

- Corpus golden test (6 cases), exit codes and text, 200-file timing.
- CLI test: exit codes 0/2/1, JSON, `--strict`, bad format.
- Translator and Twig filter unit tests; filter registration test.
