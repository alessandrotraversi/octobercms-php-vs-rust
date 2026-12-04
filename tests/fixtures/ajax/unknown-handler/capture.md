# Capture: ajax/unknown-handler

- October: v4.4.15 (october/system), local install in `php/october/`
- PHP: 8.4.28
- Theme: `themes/demo` with the `OctoberRs.Demo` twin plugin (F06)
- Date: 2026-12-04
- Command: `python3 scripts/capture-v4.py tests/fixtures/ajax/unknown-handler` against `http://127.0.0.1:8081` (`./scripts/v4.sh start`)
- Response: 400 Bad Request
- Headers kept: status line, content-type, location, x-ajax-response; Set-Cookie and Date dropped
- Stripped values: none

Theme: the repository's `themes/demo` (no per-case theme snippet). Handler that the component does not define.
