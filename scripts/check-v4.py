#!/usr/bin/env python3
"""Compare October v4 (with the OctoberRs.Demo twin) and October RS side by side (F06 contract).

Usage, from the repository root, with both running (./scripts/v4.sh start, ./scripts/init.sh):
    mise exec -- python3 scripts/check-v4.py

Checks V4-LIST-01, V4-POST-01, V4-POST-02, V4-AJAX-01, V4-AJAX-02 and prints PASS/FAIL per item.
The report is also written to .pids/check-v4.txt. Run `php artisan octoberrs:demo-seed` in
php/october afterwards: V4-AJAX-01 stores one message. Standard library only.
"""

import html.parser
import http.cookiejar
import json
import os
import sqlite3
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def env(name, default):
    value = os.environ.get(name)
    if value is None and (ROOT / ".env").is_file():
        for line in (ROOT / ".env").read_text().splitlines():
            if line.startswith(name + "="):
                value = line.split("=", 1)[1].strip().strip('"')
    return value or default


V4 = f"http://127.0.0.1:{env('OCTOBER_V4_PORT', '8081')}"
RS = f"http://127.0.0.1:{env('OCTOBER_RS_PORT', '8080')}"
V4_PATH = Path(env("OCTOBER_V4_PATH", str(ROOT / "php" / "october")))
SEED = json.loads((ROOT / "shared" / "seed" / "demo-posts.json").read_text())


class Extract(html.parser.HTMLParser):
    """Collects text and href of elements by class name."""

    def __init__(self):
        super().__init__()
        self.stack, self.found = [], {}

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        self.stack.append((tag, (attrs.get("class") or "").split(), attrs.get("href")))
        for cls in self.stack[-1][1]:
            self.found.setdefault(cls, []).append({"text": "", "href": attrs.get("href")})

    def handle_endtag(self, tag):
        while self.stack and self.stack.pop()[0] != tag:
            pass

    def handle_data(self, data):
        for _, classes, _ in self.stack:
            for cls in classes:
                self.found[cls][-1]["text"] += data

    def texts(self, cls):
        return [" ".join(e["text"].split()) for e in self.found.get(cls, [])]


def get(base, path, opener=None):
    opener = opener or urllib.request.build_opener()
    try:
        response = opener.open(base + path, timeout=30)
    except urllib.error.HTTPError as error:
        response = error
    body = response.read().decode("utf-8", errors="replace")
    page = Extract()
    page.feed(body)
    return response.status, body, page


def blog_items(body):
    """(title, href) for each `.post-list__item h3 a`."""

    class Items(html.parser.HTMLParser):
        def __init__(self):
            super().__init__()
            self.in_item = self.in_h3 = False
            self.current, self.items = None, []

        def handle_starttag(self, tag, attrs):
            attrs = dict(attrs)
            if tag == "li" and "post-list__item" in (attrs.get("class") or ""):
                self.in_item = True
            elif self.in_item and tag == "h3":
                self.in_h3 = True
            elif self.in_h3 and tag == "a":
                self.current = [attrs.get("href") or "", ""]

        def handle_endtag(self, tag):
            if tag == "a" and self.current is not None:
                self.items.append((" ".join(self.current[1].split()), self.current[0]))
                self.current = None
            elif tag == "h3":
                self.in_h3 = False
            elif tag == "li":
                self.in_item = False

        def handle_data(self, data):
            if self.current is not None:
                self.current[1] += data

    parser = Items()
    parser.feed(body)
    return parser.items


def path_of(url):
    return urllib.parse.urlsplit(url).path


def ajax(base, fields):
    jar = http.cookiejar.CookieJar()
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
    opener.open(base + "/contact", timeout=30).read()
    xsrf = next((urllib.parse.unquote(c.value) for c in jar if c.name == "XSRF-TOKEN"), "")
    request = urllib.request.Request(base + "/contact", data=urllib.parse.urlencode(fields).encode(), method="POST")
    for name, value in {
        "X-Requested-With": "XMLHttpRequest",
        "X-AJAX-HANDLER": "contactForm::onSubmit",
        "X-AJAX-PARTIALS": "contact/result",
        "X-AJAX-FLASH": "1",
        "X-XSRF-TOKEN": xsrf,
        "Content-Type": "application/x-www-form-urlencoded",
    }.items():
        request.add_header(name, value)
    try:
        response = opener.open(request, timeout=30)
    except urllib.error.HTTPError as error:
        response = error
    raw = response.read().decode("utf-8", errors="replace")
    try:
        data = json.loads(raw)
    except ValueError:
        data = {"_raw": raw[:400]}
    return response.status, data


def v4_messages():
    database = V4_PATH / "storage" / "database.sqlite"
    dotenv = V4_PATH / ".env"
    if dotenv.is_file():
        for line in dotenv.read_text().splitlines():
            if line.startswith("DB_DATABASE="):
                value = line.split("=", 1)[1].strip().strip('"')
                if value:
                    candidate = Path(value)
                    database = candidate if candidate.is_absolute() else V4_PATH / candidate
    try:
        with sqlite3.connect(f"file:{database}?mode=ro", uri=True) as db:
            return db.execute("SELECT COUNT(*) FROM demo_messages").fetchone()[0]
    except sqlite3.Error as error:
        return f"unreadable ({error})"


def main():
    results = []

    def check(item, ok, detail):
        results.append(f"{'PASS' if ok else 'FAIL'} {item}: {detail}")

    for base in (V4, RS):
        try:
            urllib.request.urlopen(base + "/", timeout=10)
        except urllib.error.HTTPError:
            pass
        except OSError as error:
            print(f"check-v4.py: nothing answers at {base} ({error})", file=sys.stderr)
            return 1

    # V4-LIST-01
    s4, b4, p4 = get(V4, "/blog")
    sr, br, pr = get(RS, "/blog")
    i4, ir = blog_items(b4), blog_items(br)
    expected = [p["title"] for p in sorted(SEED, key=lambda p: (p["published_at"], p["id"]), reverse=True)[:10]]
    check("V4-LIST-01 status", s4 == 200 and sr == 200, f"v4 {s4}, rs {sr}")
    check("V4-LIST-01 titles", [t for t, _ in i4] == [t for t, _ in ir] == expected,
          f"v4 {[t for t, _ in i4]} | rs {[t for t, _ in ir]}")
    check("V4-LIST-01 links", [path_of(h) for _, h in i4] == [path_of(h) for _, h in ir]
          and all(path_of(h).startswith("/blog/post/") for _, h in i4),
          f"v4 {[h for _, h in i4][:2]}… rs {[h for _, h in ir][:2]}…")
    c4, cr = p4.texts("pagination__current"), pr.texts("pagination__current")
    check("V4-LIST-01 pagination", c4 == cr == ["Page 1 of 3"], f"v4 {c4}, rs {cr}")

    # V4-POST-01 / 02
    s, _, page = get(V4, "/blog/post/demo-post-01")
    title = page.texts("post__title")
    check("V4-POST-01", s == 200 and title == [SEED[0]["title"]], f"{s} {title}")
    s, body, _ = get(V4, "/blog/post/no-such-post")
    _, body404, _ = get(V4, "/404")
    check("V4-POST-02", s == 404, f"status {s}; body equals GET /404: {body == body404}")

    # V4-AJAX-01 / 02
    before = v4_messages()
    status, data = ajax(V4, {"name": "Ann Lee", "email": "ann@example.com", "message": "Hello from check-v4"})
    after = v4_messages()
    text = json.dumps(data)
    check("V4-AJAX-01", status == 200 and "Ann Lee" in text and "Thanks, your message was sent." in text
          and isinstance(before, int) and after == before + 1,
          f"status {status}; messages {before} → {after}; body {text[:300]}")
    before = v4_messages()
    status, data = ajax(V4, {"name": "Ann Lee", "email": "ann@example.com", "message": ""})
    after = v4_messages()
    text = json.dumps(data)
    check("V4-AJAX-02", status == 422 and "The message field is required." in text
          and isinstance(before, int) and after == before,
          f"status {status}; messages {before} → {after}; body {text[:300]}")

    report = "\n".join(results)
    print(report)
    (ROOT / ".pids").mkdir(exist_ok=True)
    (ROOT / ".pids" / "check-v4.txt").write_text(report + "\n")
    return 0 if all(r.startswith("PASS") for r in results) else 2


if __name__ == "__main__":
    sys.exit(main())
