# Capture: components/blog-list-page-2

- October: v4.4.15 (october/system), local install in `php/october/`
- PHP: 8.4.28
- Theme: `themes/demo` with the `OctoberRs.Demo` twin plugin (F06)
- Date: 2026-12-04
- Command: `python3 scripts/capture-v4.py tests/fixtures/components/blog-list-page-2` against `http://127.0.0.1:8081` (`./scripts/v4.sh start`)
- Response: 200 OK
- Headers kept: status line, content-type, location, x-ajax-response; Set-Cookie and Date dropped
- Stripped values: none

Theme: the repository's `themes/demo` (no per-case theme snippet). blogPosts page 2: posts 11-20, previous and next links.
