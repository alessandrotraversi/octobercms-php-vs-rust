"""F13 E2E checks for one edition at one pod count, against the k3d cluster's ingress.

    python tests/e2e/suite.py --edition php|rust --pods 1|2|3 --out <report dir>

Called by tests/e2e/run.sh after `scripts/k8s/deploy.sh <edition> <pods>` (which reseeds). Requests go
to 127.0.0.1:80 (the k3d load balancer) with the edition's Host header; the browser part uses the
Mac's Google Chrome through Playwright, with axe-core from axe-playwright-python. Row counts come
from MariaDB through `kubectl exec`. Writes <out>/<edition>-<pods>.json and the normalized HTML of
every page to <out>/html/<edition>-<pods>/ for the cross-edition comparison in report.py.
"""

import argparse
import http.cookiejar
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

HOSTS = {"php": "php.octoberbench.localhost", "rust": "rust.octoberbench.localhost"}
DATABASES = {"php": "october_v4", "rust": "october_rs"}
# E2E_BASE / E2E_HOST / E2E_NO_DB exist only for dry runs against a local server.
BASE = os.environ.get("E2E_BASE", "http://127.0.0.1")
# Path -> expected status. /legacy has a PHP code section (ADR 0011): both editions answer 200, but
# October RS skips the code, so its HTML is not compared.
PAGES = {
    "/": 200,
    "/about": 200,
    "/blog": 200,
    "/blog/2": 200,
    "/blog/post/demo-post-01": 200,
    "/contact": 200,
    "/legacy": 200,
    "/no-such-page": 404,
    "/blog/post/no-such-post": 404,
}
NOT_COMPARED = {"/legacy"}
SUBMISSIONS = 50


class Client:
    """A cookie-keeping HTTP client that sends every request to the load balancer with the edition's
    Host header, so each request may land on any pod (no sticky sessions, ADR 0020)."""

    def __init__(self, host):
        self.host = host
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.jar))

    def xsrf(self):
        return next((urllib.parse.unquote(c.value) for c in self.jar if c.name == "XSRF-TOKEN"), "")

    def request(self, method, path, headers=None, form=None):
        data = urllib.parse.urlencode(form).encode() if form is not None else None
        req = urllib.request.Request(BASE + path, data=data, method=method)
        req.add_header("Host", self.host)
        for name, value in (headers or {}).items():
            req.add_header(name, value)
        if data is not None:
            req.add_header("Content-Type", "application/x-www-form-urlencoded")
        try:
            response = self.opener.open(req, timeout=30)
        except urllib.error.HTTPError as error:
            response = error
        body = response.read().decode("utf-8", errors="replace")
        return response.status, dict(response.headers), body

    def ajax(self, form, handler="contactForm::onSubmit", token=True, extra=None):
        headers = {
            "X-Requested-With": "XMLHttpRequest",
            "X-AJAX-HANDLER": handler,
            "X-AJAX-PARTIALS": "contact/result",
            "X-AJAX-FLASH": "1",
        }
        if token:
            headers["X-XSRF-TOKEN"] = self.xsrf()
        headers.update(extra or {})
        return self.request("POST", "/contact", headers, form)


def rows(edition):
    """Rows in demo_messages of the edition's database, read inside the MariaDB pod."""
    if os.environ.get("E2E_NO_DB"):
        return 0
    sql = f"SELECT COUNT(*) FROM {DATABASES[edition]}.demo_messages"
    out = subprocess.run(
        ["kubectl", "-n", "octoberbench-db", "exec", "mariadb-0", "--", "sh", "-c",
         f'mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" -N -e "{sql}"'],
        capture_output=True, text=True, check=True)
    return int(out.stdout.strip())


def normalizer():
    """The golden-check normalizations (docs/qa/test-plan.md N1-N3), plus N6: the edition's origin."""
    import importlib.util
    root = Path(__file__).resolve().parents[2]
    spec = importlib.util.spec_from_file_location("golden", root / "scripts" / "golden-check.py")
    golden = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(golden)

    def normalize(text, host):
        text = text.replace(f"http://{host}", "{{origin}}")                                   # N6
        return golden.normalize_html(text)
    return normalize


def check(results, name, ok, detail, failure=None):
    results.append({"check": name, "ok": bool(ok), "detail": detail, "failure": None if ok else failure})
    print(f"{'PASS' if ok else 'FAIL'} {name}: {detail}", flush=True)


def http_checks(edition, pods, out, results):
    host = os.environ.get("E2E_HOST", HOSTS[edition])
    normalize = normalizer()
    html_dir = out / "html" / f"{edition}-{pods}"
    html_dir.mkdir(parents=True, exist_ok=True)
    client = Client(host)
    for path, want in PAGES.items():
        status, headers, body = client.request("GET", path)
        check(results, f"status {path}", status == want, f"{status} (expected {want})",
              {"request": f"GET {path} Host: {host}", "status": status, "body": body[:2000]})
        if path not in NOT_COMPARED:
            name = path.strip("/").replace("/", "_") or "home"
            (html_dir / f"{name}.html").write_text("\n".join(normalize(body, host)) + "\n")

    # 50 consecutive submissions on one session; each request may hit any pod.
    client = Client(host)
    client.request("GET", "/contact")
    before = rows(edition)
    failures = []
    for i in range(1, SUBMISSIONS + 1):
        form = {"name": f"E2E {i}", "email": f"e2e{i}@example.com", "message": f"Submission {i} of {SUBMISSIONS}"}
        status, headers, body = client.ajax(form)
        try:
            ok = status == 200 and json.loads(body)["__ajax"]["ok"] is True
        except (ValueError, KeyError, TypeError):
            ok = False
        if not ok:
            failures.append({"request": f"POST /contact #{i} contactForm::onSubmit", "status": status, "body": body[:2000]})
    added = rows(edition) - before
    check(results, f"{SUBMISSIONS} contact submissions", not failures and added == SUBMISSIONS,
          f"{SUBMISSIONS - len(failures)}/{SUBMISSIONS} succeeded, {added} rows added",
          failures[:3] or {"rows_added": added})

    # Validation error and flash message (HTTP level).
    status, _, body = client.ajax({"name": "Ann", "email": "ann@example.com", "message": ""})
    invalid = json.loads(body).get("__ajax", {}).get("invalid", {}) if status == 422 else {}
    check(results, "validation error", status == 422 and "message" in invalid,
          f"{status}, invalid fields {sorted(invalid) if isinstance(invalid, dict) else invalid}",
          {"request": "POST /contact with an empty message", "status": status, "body": body[:2000]})
    status, _, body = client.ajax({"name": "Ann", "email": "ann@example.com", "message": "Flash please"})
    check(results, "flash message", status == 200 and "Thanks, your message was sent." in body,
          f"{status}", {"request": "POST /contact valid", "status": status, "body": body[:2000]})

    # A forged submission, as another site can make a visitor's browser send it: a plain HTML
    # form POST (no custom headers: X-AJAX-HANDLER or X-Requested-With would need a CORS
    # preflight), the visitor's cookies, a cross-site Origin, the handler named in the body, no
    # token. It must not run the handler: nothing stored.
    before = rows(edition)
    victim = Client(host)
    victim.request("GET", "/contact")
    forged = {"Origin": "https://attacker.example", "Referer": "https://attacker.example/page",
              "Sec-Fetch-Site": "cross-site", "Sec-Fetch-Mode": "navigate", "Sec-Fetch-Dest": "document"}
    status, _, body = victim.request("POST", "/contact", forged, {
        "_handler": "contactForm::onSubmit", "name": "Mallory", "email": "m@example.com", "message": "Forged form"})
    added = rows(edition) - before
    check(results, "CSRF: forged cross-site form post runs nothing", added == 0,
          f"{status}, {added} rows added",
          {"request": "POST /contact form-encoded from Origin https://attacker.example, _handler in the body, no token",
           "status": status, "body": body[:2000]})

    # Recorded, not judged: AJAX requests without a token. Their custom headers cannot be sent
    # cross-site by a browser without a CORS preflight, so they are not a CSRF path.
    for label, extra in (("no Origin", {}), ("cross-site Origin", {
            "Origin": "https://attacker.example", "Sec-Fetch-Site": "cross-site", "Sec-Fetch-Mode": "cors"})):
        before = rows(edition)
        client = Client(host)
        client.request("GET", "/contact")
        status, _, _ = client.ajax({"name": "Script", "email": "s@example.com", "message": "No token"},
                                   token=False, extra=extra)
        detail = f"{status}, {rows(edition) - before} rows added"
        results.append({"check": f"info: AJAX without a token, {label} (not judged)", "ok": True,
                        "detail": detail, "failure": None})
        print(f"INFO AJAX without a token, {label}: {detail}", flush=True)


def browser_checks(edition, results):
    from axe_playwright_python.sync_playwright import Axe
    from playwright.sync_api import expect, sync_playwright

    host = os.environ.get("E2E_HOST", HOSTS[edition])
    axe = Axe()
    with sync_playwright() as p:
        # Google Chrome when installed; otherwise Playwright's Chromium (run.sh installs it).
        channel = os.environ.get("E2E_CHROME_CHANNEL", "chrome")
        executable = os.environ.get("E2E_CHROME")
        launch = {"executable_path": executable} if executable else {"channel": channel} if channel else {}
        browser = p.chromium.launch(**launch, headless=True,
                                    args=["--host-resolver-rules=MAP *.octoberbench.localhost 127.0.0.1"])
        for path, want in PAGES.items():
            page = browser.new_page()
            errors = []
            page.on("console", lambda m, e=errors: e.append(m.text) if m.type == "error" else None)
            page.on("pageerror", lambda exc, e=errors: e.append(str(exc)))
            page.goto(f"http://{host}{path}")
            # A 404 page logs the failed document request itself; that is the expected status.
            real = [e for e in errors if not (want == 404 and "404" in e)]
            check(results, f"console {path}", not real, f"{len(real)} console error(s)", {"errors": real})
            report = axe.run(page).response
            bad = [{"id": v["id"], "impact": v["impact"], "nodes": len(v["nodes"])}
                   for v in report["violations"] if v["impact"] in ("serious", "critical")]
            check(results, f"axe {path}", not bad, f"{len(bad)} serious/critical violation(s)", {"violations": bad})
            page.close()

        # The contact form in the browser: field error, then result partial and flash, no reload.
        page = browser.new_page()
        loads = []
        page.on("load", lambda: loads.append(page.url))
        page.goto(f"http://{host}/contact")
        ok, detail = True, "field error, result partial and flash shown without a reload"
        try:
            page.fill("#contact-name", "Ann")
            page.fill("#contact-email", "ann@example.com")
            page.click("button[type=submit]")
            expect(page.locator('[data-validate-for="message"]')).to_have_text("The message field is required.")
            page.fill("#contact-message", "Hello from the E2E browser")
            page.click("button[type=submit]")
            expect(page.locator("#contact-result .contact-result")).to_contain_text("Ann")
            expect(page.locator(".jax-flash-message")).to_contain_text("Thanks, your message was sent.")
            if len(loads) != 1:
                ok, detail = False, f"{len(loads)} document loads"
        except AssertionError as error:
            ok, detail = False, str(error).splitlines()[0]
        check(results, "browser contact form", ok, detail, {"page": f"http://{host}/contact"})
        browser.close()


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--edition", choices=HOSTS, required=True)
    args.add_argument("--pods", type=int, choices=(1, 2, 3), required=True)
    args.add_argument("--out", required=True)
    opts = args.parse_args()
    out = Path(opts.out)
    out.mkdir(parents=True, exist_ok=True)
    started = time.time()
    results = []
    try:
        http_checks(opts.edition, opts.pods, out, results)
    except Exception as error:  # a crash is a failed check, never a missing record
        check(results, "HTTP checks ran", False, f"{type(error).__name__}: {error}", {"error": repr(error)})
    try:
        browser_checks(opts.edition, results)
    except Exception as error:
        check(results, "browser checks ran", False, f"{type(error).__name__}: {str(error).splitlines()[0]}", {"error": str(error)[:2000]})
    record = {"edition": opts.edition, "pods": opts.pods, "seconds": round(time.time() - started, 1), "checks": results}
    (out / f"{opts.edition}-{opts.pods}.json").write_text(json.dumps(record, indent=1) + "\n")
    return 0 if all(r["ok"] for r in results) else 1


if __name__ == "__main__":
    sys.exit(main())
