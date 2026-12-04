#!/usr/bin/env python3
"""Replay the October v4 reference fixtures against October RS and compare (october-parity §3).

Usage, from the repository root, with October RS running (./scripts/init.sh):
    python3 scripts/golden-check.py                      # every case under tests/fixtures/
    python3 scripts/golden-check.py tests/fixtures/ajax/contact-valid

Normalizations N1-N5 are defined in docs/qa/test-plan.md. A case with a `divergence.md` file is a
documented, deliberate difference: it is reported but does not fail the run. Reseed October RS
afterwards if an AJAX case stored a message. Exit 1 on any undocumented difference.
"""

import difflib
import importlib.util
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("capture", ROOT / "scripts" / "capture-v4.py")
capture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(capture)

import http.cookiejar  # noqa: E402
import urllib.error  # noqa: E402
import urllib.request  # noqa: E402


def normalize_html(text):
    for pattern, replacement, _ in capture.VOLATILE:
        text = pattern.sub(replacement, text)
    text = re.sub(r"http://127\.0\.0\.1:\d+", "{{origin}}", text)                      # N2
    text = re.sub(r">\s+<", ">\n<", text)                                               # N1
    text = re.sub(r'(src|href)="[^"]*/([^/"?]+\.(?:js|css))(\?[^"]*)?"', r'\1="{{asset}}/\2"', text)  # N3
    return [line.strip() for line in text.splitlines() if line.strip()]


def status_and_headers(lines):
    """N5: the reason phrase depends on the web server, not on October."""
    first, rest = lines[0].split()[:2], lines[1:]
    return [" ".join(first)] + rest


def compare(case, base):
    requests = capture.parse_requests((case / "request.http").read_text())
    jar = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar), capture.NoRedirect)
    for request in requests[:-1]:
        capture.send(opener, jar, base, request)
    status, reason, headers, body = capture.send(opener, jar, base, requests[-1])

    expected = case / "expected"
    want_headers = (expected / "headers.txt").read_text().splitlines()
    got_headers = [f"HTTP/1.1 {status} {reason}"] + [
        f"{name}: {headers[name]}" for name in capture.KEPT_HEADERS if headers.get(name)
    ]
    problems = []
    if status_and_headers(want_headers) != status_and_headers(got_headers):
        problems.append(f"headers: expected {want_headers}, got {got_headers}")
    text = body.decode("utf-8", errors="replace")
    if (expected / "response.json").is_file():
        want = json.loads((expected / "response.json").read_text())                    # N4
        try:
            got = json.loads(text)
        except ValueError:
            got = text
        if want != got:
            problems.append(f"json: expected {json.dumps(want)[:600]}\n          got {json.dumps(got)[:600]}")
    else:
        want = normalize_html((expected / "response.html").read_text())
        got = normalize_html(text)
        diff = list(difflib.unified_diff(want, got, "october-v4", "october-rs", n=1, lineterm=""))
        if diff:
            problems.append("html:\n" + "\n".join("    " + line for line in diff[:80]))
    return problems


def main(argv):
    base = f"http://127.0.0.1:{os.environ.get('OCTOBER_RS_PORT', '8080')}"
    cases = [Path(a).resolve() for a in argv] or sorted(
        p.parent.parent for t in capture.TOPICS for p in (capture.FIXTURES / t).glob("*/expected/headers.txt")
    )
    try:
        urllib.request.urlopen(base + "/", timeout=10)
    except urllib.error.HTTPError:
        pass
    except OSError as error:
        print(f"golden-check.py: October RS is not reachable at {base} ({error}); run ./scripts/init.sh", file=sys.stderr)
        return 2
    failures = 0
    for case in cases:
        rel = case.relative_to(capture.FIXTURES)
        problems = compare(case, base)
        if not problems:
            print(f"SAME      {rel}")
        elif (case / "divergence.md").is_file():
            print(f"DIVERGES  {rel} (documented in {rel}/divergence.md)")
        else:
            failures += 1
            print(f"DIFF      {rel}")
            for problem in problems:
                print("  " + problem)
    print(f"{len(cases) - failures}/{len(cases)} cases match October v4 or are documented divergences")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
