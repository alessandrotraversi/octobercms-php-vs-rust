#!/usr/bin/env python3
"""Capture reference fixtures from a local October v4 (october-parity skill, section 2).

Usage (from the repository root, October v4 running with ./scripts/v4.sh start):
    mise exec -- python3 scripts/capture-v4.py tests/fixtures/<topic>/<case> [...]
    mise exec -- python3 scripts/capture-v4.py --all

Each case folder holds `request.http`: one or more requests separated by a line `###`. Earlier
requests only set up the session (cookies); the last one is captured. Format of one request:

    POST /contact
    X-AJAX-HANDLER: contactForm::onSubmit
    X-XSRF-TOKEN: {{xsrf}}

    name=Ann&email=ann%40example.com&message=Hello

`{{xsrf}}` is replaced by the session's XSRF-TOKEN cookie. The script writes `expected/headers.txt`
(status line plus an allow-list of headers), `expected/response.html` or `expected/response.json`,
and `capture.md`. Volatile values are replaced by fixed markers listed in capture.md and in
docs/qa/test-plan.md. Standard library only; never point it at a site that is not local.
"""

import datetime
import http
import http.cookiejar
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "tests" / "fixtures"
TOPICS = ("routing", "rendering", "components", "ajax")
KEPT_HEADERS = ("content-type", "location", "x-ajax-response")

# (pattern, replacement, description) applied to bodies; each match is recorded in capture.md.
VOLATILE = [
    (re.compile(r'(<meta name="csrf-token" content=")[^"]*(")'), r"\1{{csrf}}\2", "CSRF token in the csrf-token meta tag"),
    (re.compile(r'(name="_token" value=")[^"]*(")'), r"\1{{csrf}}\2", "CSRF token in hidden _token inputs"),
    (re.compile(r'(name="_session_key" value=")[^"]*(")'), r"\1{{session_key}}\2", "session key in hidden _session_key inputs"),
]


def port() -> int:
    env = os.environ.get("OCTOBER_V4_PORT")
    if not env and (ROOT / ".env").is_file():
        for line in (ROOT / ".env").read_text().splitlines():
            if line.startswith("OCTOBER_V4_PORT="):
                env = line.split("=", 1)[1].strip()
    return int(env or 8081)


def parse_requests(text: str):
    requests = []
    for block in re.split(r"(?m)^###\s*$", text):
        block = block.strip("\n")
        if not block.strip():
            continue
        head, _, body = block.partition("\n\n")
        lines = [l for l in head.splitlines() if l.strip() and not l.startswith("#")]
        method, path = lines[0].split(None, 1)
        headers = [tuple(part.strip() for part in l.split(":", 1)) for l in lines[1:]]
        requests.append((method.upper(), path.strip(), headers, body.strip()))
    return requests


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def send(opener, jar, base, request):
    method, path, headers, body = request
    xsrf = next((urllib.parse.unquote(c.value) for c in jar if c.name == "XSRF-TOKEN"), "")
    data = body.replace("{{xsrf}}", xsrf).encode() if body else None
    req = urllib.request.Request(base + path, data=data, method=method)
    for name, value in headers:
        req.add_header(name, value.replace("{{xsrf}}", xsrf))
    if data is not None and not any(n.lower() == "content-type" for n, _ in headers):
        req.add_header("Content-Type", "application/x-www-form-urlencoded")
    try:
        response = opener.open(req, timeout=30)
    except urllib.error.HTTPError as error:
        response = error
    return response.status, response.reason, response.headers, response.read()


def versions(v4: Path) -> dict:
    out = {"october": "unknown", "php": "unknown"}
    lock = v4 / "composer.lock"
    if lock.is_file():
        for package in json.loads(lock.read_text()).get("packages", []):
            if package.get("name") == "october/system":
                out["october"] = package.get("version", "unknown")
    try:
        out["php"] = subprocess.run(["php", "-r", "echo PHP_VERSION;"], capture_output=True, text=True, check=True).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        pass
    return out


def capture(case: Path, base: str, info: dict) -> str:
    requests = parse_requests((case / "request.http").read_text())
    jar = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar), NoRedirect)
    for request in requests[:-1]:
        send(opener, jar, base, request)
    status, reason, headers, body = send(opener, jar, base, requests[-1])

    expected = case / "expected"
    expected.mkdir(exist_ok=True)
    for old in expected.glob("response.*"):
        old.unlink()
    if not reason or reason == "<none>":
        try:
            reason = http.HTTPStatus(status).phrase
        except ValueError:
            reason = ""
    header_lines = [f"HTTP/1.1 {status} {reason}".rstrip()]
    header_lines += [f"{name}: {headers[name]}" for name in KEPT_HEADERS if headers.get(name)]
    (expected / "headers.txt").write_text("\n".join(header_lines) + "\n")

    text = body.decode("utf-8", errors="replace")
    stripped = []
    for pattern, replacement, description in VOLATILE:
        text, count = pattern.subn(replacement, text)
        if count:
            stripped.append(f"{description} ({count}×)")
    is_json = "json" in (headers.get("content-type") or "")
    if is_json:
        text = json.dumps(json.loads(text), indent=2, ensure_ascii=False, sort_keys=False) + "\n"
    (expected / ("response.json" if is_json else "response.html")).write_text(text)

    command = f"python3 scripts/capture-v4.py {case.relative_to(ROOT)}"
    notes = (case / "notes.md").read_text().strip() if (case / "notes.md").is_file() else ""
    lines = [
        f"# Capture: {case.relative_to(FIXTURES)}",
        "",
        f"- October: {info['october']} (october/system), local install in `php/october/`",
        f"- PHP: {info['php']}",
        f"- Theme: `themes/demo` with the `OctoberRs.Demo` twin plugin (F06)",
        f"- Date: {datetime.date.today().isoformat()}",
        f"- Command: `{command}` against `{base}` (`./scripts/v4.sh start`)",
        f"- Response: {status} {reason}",
        "- Headers kept: status line, " + ", ".join(KEPT_HEADERS) + "; Set-Cookie and Date dropped",
        "- Stripped values: " + ("; ".join(stripped) if stripped else "none"),
    ]
    if notes:
        lines += ["", notes]
    (case / "capture.md").write_text("\n".join(lines) + "\n")
    return f"{case.relative_to(ROOT)}: {status}"


def main(argv):
    if not argv:
        print(__doc__, file=sys.stderr)
        return 2
    cases = sorted(p.parent for t in TOPICS for p in (FIXTURES / t).glob("*/request.http")) if argv == ["--all"] else [Path(a).resolve() for a in argv]
    base = f"http://127.0.0.1:{port()}"
    try:
        urllib.request.urlopen(base + "/", timeout=10)
    except urllib.error.HTTPError:
        pass
    except OSError as error:
        print(f"capture-v4.py: October v4 is not reachable at {base} ({error}); run ./scripts/v4.sh start", file=sys.stderr)
        return 1
    v4 = Path(os.environ.get("OCTOBER_V4_PATH") or ROOT / "php" / "october")
    info = versions(v4)
    for case in cases:
        if not (case / "request.http").is_file():
            print(f"capture-v4.py: no request.http in {case}", file=sys.stderr)
            return 1
        print(capture(case, base, info))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
