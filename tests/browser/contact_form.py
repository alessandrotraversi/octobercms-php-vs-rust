"""F08 browser check: the contact form submits through the Larajax client without a page reload.

Usage: python3 tests/browser/contact_form.py http://127.0.0.1:8080
The theme must have a `/contact` page with `{% framework extras %}`, `{% component "contactForm" %}`
and a `partials/contact/result.htm` partial (the demo theme does, from F10). Needs Playwright for
Python and Chrome or Chromium (`CHROME` names the executable). F13 runs it against the cluster.
"""

import os
import sys

from playwright.sync_api import expect, sync_playwright


def main(base_url: str) -> int:
    executable = os.environ.get("CHROME", "/usr/bin/google-chrome")
    with sync_playwright() as p:
        launch = {"executable_path": executable} if os.path.exists(executable) else {}
        browser = p.chromium.launch(headless=True, **launch)
        page = browser.new_page()
        # Document loads only (same-document history updates are not reloads).
        loads = []
        page.on("load", lambda: loads.append(page.url))
        page.goto(f"{base_url}/contact")
        page.evaluate("window.__noReload = 'still here'")

        # Empty message: a field error next to the field, the other values kept, nothing reloaded.
        page.fill("#contact-name", "Ann")
        page.fill("#contact-email", "ann@example.com")
        page.click("button[type=submit]")
        error = page.locator('[data-validate-for="message"]')
        expect(error).to_have_text("The message field is required.")
        expect(error).to_have_class("contact-form__error jax-visible")
        expect(page.locator("#contact-name")).to_have_value("Ann")
        expect(page.locator("#contact-email")).to_have_value("ann@example.com")

        # Valid submission: the result partial and the flash message, still no reload.
        page.fill("#contact-message", "Hello from the browser")
        page.click("button[type=submit]")
        expect(page.locator("#contact-result .contact-result")).to_have_text("Thanks, Ann!")
        expect(page.locator(".jax-flash-message")).to_contain_text("Thanks, your message was sent.")

        assert page.evaluate("window.__noReload") == "still here", "the page reloaded"
        assert len(loads) == 1, f"expected one document load, saw {loads}"
        browser.close()
    print("contact form: validation error, result partial and flash shown without a page reload")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1].rstrip("/") if len(sys.argv) > 1 else "http://127.0.0.1:8080"))
