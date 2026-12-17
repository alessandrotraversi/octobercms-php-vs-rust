# October RS

> **Not affiliated with or endorsed by October CMS.** October RS is an independent research project.
> October CMS is a trademark of its owners; the name is used with the October team's permission.

October RS is a research proof of concept that serves October CMS themes on
Laravel Rust (0.1.5, built on Axum and Tokio). It answers one question:

**Can an October CMS theme run on Laravel Rust without its author rewriting it?**

For classic themes, the answer so far is yes. The same theme renders the same HTML on October v4 and
on October RS. On the same CPU, October RS served 11.5 to 18.4 times the requests per second of
October v4 running on Laravel Octane, its fastest supported setup (and 20 to 37 times October v4 on
php-fpm).

October RS is a study of Laravel Rust on a real system, not a replacement for October CMS: plugins,
PHP code sections, Tailor and the backend do not run on it (see below), and October CMS has no plans
for a Rust runtime. The method and the first results are written up in
[Can an October CMS theme run on Rust unchanged? How I tested it](https://medium.com/@alessandro.traversi/can-an-october-cms-theme-run-on-rust-unchanged-how-i-tested-it-897e21e56802).

## What works, and what does not

| Works today | Not supported |
| --- | --- |
| Theme files read at runtime: pages, layouts, partials, content, INI settings, no build step | PHP code sections (`function onStart()`, handlers in pages): they cannot run on Rust |
| Page routing from `url = "/blog/:slug?"`, parameters and defaults included | Plugins: they are PHP. The PoC ships Rust versions of three components instead |
| October's Twig dialect rewritten for MiniJinja: `{% partial %}`, `{% component %}`, `{% placeholder %}`, `{% put %}`, `{% framework %}`, `{% styles %}`, `{% scripts %}`, `{% flash %}`, `\|page`, `\|theme`, `\|md_safe` and more | Tailor (October v4's content system), so the v4 demo theme does not run |
| Components `blogPosts`, `blogPost`, `contactForm`, `resources` | The backend |
| AJAX handlers over October's wire protocol, with the Larajax 3.1.0 client | |
| `compat:check`: lists, file by file and line by line, what in a theme will not carry over | |

October's own public v1 demo theme runs unedited. `compat:check` flags exactly two things in it: one
PHP code section and one plugin component.

## One documented difference: CSRF on AJAX requests

October v4 runs an AJAX handler without checking the CSRF token. That is by design: a handler only
runs when the request carries `X-Requested-With` and `X-AJAX-HANDLER`, which a browser cannot send
cross-site without a CORS preflight, and the form postback path does check the token. October RS
checks the token on AJAX requests too, so a client without a token gets 419 instead of 200. Details:
[`tests/fixtures/ajax/no-csrf/divergence.md`](tests/fixtures/ajax/no-csrf/divergence.md).

## How compatibility was checked

1. **Reference output from October.** October v4.4.15 was installed locally and sent the same requests
   a visitor would. Its responses are stored as fixtures in [`tests/fixtures/`](tests/fixtures/)
   (rendering, routing, components, AJAX), each with a `capture.md` saying how it was captured.
2. **Golden comparison.** October RS renders the same theme for the same requests, and
   [`scripts/golden-check.py`](scripts/golden-check.py) compares the two. Only the normalizations
   listed in [`docs/qa/test-plan.md`](docs/qa/test-plan.md) are allowed. Result: all 14 cases match,
   with the documented CSRF difference above.
3. **End-to-end suite.** [`tests/e2e/`](tests/e2e/) runs 43 checks in Google Chrome against both
   runtimes at 1, 2 and 3 servers behind a load balancer: 6 setups, all passing.

No October CMS source code was read, copied or translated. The work is based on the public
documentation and on observed behavior only.

## Run it

Tool versions come from [`mise.toml`](mise.toml) (Rust 1.99 or later).

```bash
mise trust && mise install
cp .env.example .env        # APP_KEY is written on the first run; October v4 keys are only for the PHP edition
./scripts/init.sh           # builds and starts October RS with themes/demo on http://localhost:8080
./scripts/stop.sh

rust/target/release/october-rs compat:check themes/demo     # what would not carry over
```

The test theme, [`themes/demo/`](themes/demo/), is written in October's format for this project.
Copy any classic October theme next to it and point `OCTOBER_RS_THEME` at it to try your own.

To run October v4 side by side for comparison, see [`php/README.md`](php/README.md).

## Benchmark

Both runtimes serve the same theme and the same data in a local k3d cluster: 1 CPU and 1 GiB per
server, one runtime at a time, the database reseeded before every deploy, `oha` as the load
generator. The matrix covers 2 runtimes, 1 to 3 servers, 4 pages, 10, 50 and 100 connections, and
3 repetitions: 216 runs per full benchmark.

October v4 was measured in two setups: php-fpm, which boots the framework on every request, and
Laravel Octane (Swoole), which keeps it in memory (ADR 0023, suggested by the October team).
Requests per second with 1 server and 50 connections, median of 3 runs:

| Page | October v4, php-fpm | October v4, Octane | October RS | RS ÷ Octane |
| --- | ---: | ---: | ---: | ---: |
| Home `/` | 146 | 272 | 3,934 | 14.4× |
| Blog list `/blog` | 141 | 262 | 3,417 | 13.1× |
| Blog post | 144 | 287 | 4,578 | 15.9× |
| About `/about` | 150 | 307 | 5,588 | 18.2× |

Across the whole matrix, Octane gives October v4 about twice the throughput of php-fpm, and October RS
serves 11.5 to 18.4 times the requests per second of October v4 on Octane. Memory per server: php-fpm
64 to 88 MiB, Octane 204 to 222 MiB, October RS 11 to 21 MiB.

- Octane results: [`benchmarks/results/2026-12-10-k3d-octane.md`](benchmarks/results/2026-12-10-k3d-octane.md).
- php-fpm results: [`2026-12-06-k3d.md`](benchmarks/results/2026-12-06-k3d.md) and
  [`2026-12-06-k3d-2.md`](benchmarks/results/2026-12-06-k3d-2.md).
- Every result folder holds the raw `oha` records, the hardware, the image versions and the exact
  commands.
- Method and how to rerun it: [`benchmarks/README.md`](benchmarks/README.md).

All numbers come from one Mac mini (Apple M4 Pro, 24 GiB). Expect other absolute numbers on other
hardware; the ratio is the more portable finding. At 3 servers the load generator and the ingress
share the machine, so October RS's scaling there is partly limited by the environment.

## Where things are

```
rust/crates/october-rs/      theme loader, router, Twig translation, components, AJAX, compat:check
rust/crates/october-rs-cli/  the october-rs binary
themes/demo/                 the test theme, in October's format
tests/fixtures/              reference output captured from October v4.4.15
tests/e2e/                   end-to-end suite (Playwright)
benchmarks/                  benchmark scripts and results
php/                         the October v4 setup used for comparison (October itself is not committed)
docs/design-doc.md           technical design
docs/adr/                    architecture decisions
docs/product/parity/         the October behaviors reproduced, each with its source
```

The repository was built with an AI-assisted workflow; `AGENTS.md`, `.claude/` and the `docs/F*`
folders hold its specs, contracts and evaluation reports.

## Rights

Copyright © 2026 Alessandro Traversi. All rights reserved.

This repository is public for reading as a research project. No license to use, copy, modify or
distribute it is granted. October CMS is a trademark of its owners; this project is not affiliated
with or endorsed by October CMS. No October CMS source code is included. Third-party code is listed in
[`THIRD_PARTY.md`](THIRD_PARTY.md).
