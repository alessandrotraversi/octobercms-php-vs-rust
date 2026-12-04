# Capture: components/blog-list-past-end

- October: v4.4.15 (october/system), local install in `php/october/`
- PHP: 8.4.28
- Theme: `themes/demo` with the `OctoberRs.Demo` twin plugin (F06)
- Date: 2026-12-04
- Command: `python3 scripts/capture-v4.py tests/fixtures/components/blog-list-past-end` against `http://127.0.0.1:8081` (`./scripts/v4.sh start`)
- Response: 200 OK
- Headers kept: status line, content-type, location, x-ajax-response; Set-Cookie and Date dropped
- Stripped values: none

Theme: the repository's `themes/demo` (no per-case theme snippet). blogPosts past the last page: empty list, current = 4.
