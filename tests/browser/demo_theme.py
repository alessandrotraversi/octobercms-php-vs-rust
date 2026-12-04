"""F10 browser check for themes/demo: every page loads with the expected status, no console errors,
and no serious or critical axe-core violations (WCAG 2.2 AA rules).

Usage: python3 tests/browser/demo_theme.py <base URL> <path to axe.min.js> [screenshot folder]
Get axe-core with `npm pack axe-core@4` (MPL-2.0; used by the test only, never vendored).
"""

import os
import sys

from playwright.sync_api import sync_playwright

PAGES = [
    ("/", 200),
    ("/about", 200),
    ("/blog", 200),
    ("/blog/2", 200),
    ("/blog/post/demo-post-03", 200),
    ("/contact", 200),
    ("/this-page-does-not-exist", 404),
]
AXE_TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]


def main(base_url: str, axe_path: str, shots: str | None) -> int:
    axe = open(axe_path, encoding="utf-8").read()
    executable = os.environ.get("CHROME", "/usr/bin/google-chrome")
    failures = []
    with sync_playwright() as p:
        launch = {"executable_path": executable} if os.path.exists(executable) else {}
        browser = p.chromium.launch(headless=True, **launch)
        for width, label in [(1280, "desktop"), (390, "mobile")]:
            page = browser.new_page(viewport={"width": width, "height": 900})
            errors = []
            page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
            page.on("pageerror", lambda e: errors.append(str(e)))
            for path, status in PAGES:
                errors.clear()
                response = page.goto(f"{base_url}{path}", wait_until="networkidle")
                if response is None or response.status != status:
                    failures.append(f"{label} {path}: status {response.status if response else None}, expected {status}")
                page.add_script_tag(content=axe)
                result = page.evaluate(
                    "async (tags) => await axe.run(document, { runOnly: { type: 'tag', values: tags } })", AXE_TAGS
                )
                for violation in result["violations"]:
                    if violation["impact"] in ("serious", "critical"):
                        targets = [n["target"] for n in violation["nodes"]][:3]
                        failures.append(f"{label} {path}: axe {violation['id']} ({violation['impact']}) {targets}")
                # A 404 response logs a console error in Chrome by design; only that one is expected.
                real = [e for e in errors if not (status == 404 and "404" in e)]
                if real:
                    failures.append(f"{label} {path}: console errors {real}")
                if shots:
                    name = path.strip("/").replace("/", "-") or "home"
                    page.screenshot(path=os.path.join(shots, f"{label}-{name}.png"), full_page=True)
            page.close()
        browser.close()
    for failure in failures:
        print("FAIL", failure)
    print(f"{len(PAGES)} pages x 2 viewports checked, {len(failures)} problems")
    return 1 if failures else 0


if __name__ == "__main__":
    if len(sys.argv) < 3:
        print(__doc__)
        sys.exit(2)
    sys.exit(main(sys.argv[1].rstrip("/"), sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else None))
