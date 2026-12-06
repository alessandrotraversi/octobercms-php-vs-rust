# October RS

## 1. Executive Summary

October RS is a proof of concept that runs October CMS themes on Laravel Rust, the Rust framework Laravel released in beta on 1 December 2026. It reads an October theme folder as it is (layouts, pages, partials, content and assets in October's `.htm` format), serves it from one compiled Rust binary, and reports clearly anything in the theme that cannot run.

The primary audience is the October CMS team, who will decide whether October RS becomes an official edition. The PoC exists to answer one question with evidence they can check: can an October CMS theme run on Laravel Rust without its author rewriting it? Theme authors and agencies are the later audience; the PoC is built so that they never need to write Rust to use it.

At a high level, October RS parses theme files at runtime, translates October's Twig dialect into MiniJinja, routes requests by each page's `url` pattern, renders pages inside their layouts, runs Rust implementations of components and AJAX handlers, and ships a `compat:check` command that audits a theme. Every behavior that must match October is checked against output captured from a local October v4 install, and a reproducible benchmark and end-to-end suite compare both editions in a local Kubernetes cluster (k3d) at 1, 2 and 3 pods, on the same theme and data.

## 2. Problem and Opportunity

### The Problem

**A runtime switch normally means a rewrite**
- Moving a site from one CMS runtime to another usually means rewriting templates, which no agency will do for hundreds of client sites.
- October themes mix INI settings, PHP code sections and Twig markup in one file; any new runtime has to accept that format as it is.
- Without proof that existing themes run unchanged, the October team has no reason to invest in a Rust edition.

**The October team has to decide on promises, not evidence**
- Laravel Rust is days old (first beta 1 December 2026, stable planned after six to eight weeks of feedback); claims about it are mostly marketing.
- A proposal without running code asks the team to spend scarce time on a hypothesis.
- Performance claims for Rust web stacks are often unreproducible, so a headline number alone damages credibility.

**Incompatibilities are found too late**
- Theme authors discover unsupported constructs only when a page renders blank or breaks in production.
- PHP code sections (`function onStart()`) cannot run in Rust at all, and nothing today tells an author which pages depend on them.
- Without a precise report, estimating the cost of moving a real site is guesswork.

**Twig and MiniJinja are close but not equal**
- October relies on tags MiniJinja does not have (`{% partial %}`, `{% component %}`, `{% placeholder %}`, `{% put %}`, `{% framework %}`, `{% styles %}`, `{% scripts %}`, `{% flash %}`), and MiniJinja has no custom tags.
- Small syntax differences (map iteration, the `empty` test, `|raw`, `{% verbatim %}`) break templates silently if not handled.

### The Opportunity

- Rewrite cost → October RS reads October's `.htm` format directly and translates the Twig dialect at load time, so the theme author edits nothing.
- Decisions on promises → a working PoC plus golden-output tests against captures from a real October v4 install gives the team evidence they can rerun.
- Unreproducible numbers → a benchmark with published hardware, cluster, theme, data and commands, both editions in the same local k3d cluster behind the same ingress, with identical per-pod resources at 1, 2 and 3 pods, reproducible from one README.
- Late incompatibilities → `compat:check` lists every unsupported construct with file, line and reason before anything is deployed.
- Twig/MiniJinja gaps → a line-preserving translator with a source map turns October tags into MiniJinja constructs and points every error at the original theme line.
- Differentiator: the first CMS on Laravel Rust, built to strengthen October's licensing and Marketplace business rather than fork it.

## 3. Target Audience

### Primary Users

**October CMS core team (decision makers)**
- Small team running a licensing business: one license per site, Marketplace revenue share, partner program.
- Need evidence they can reproduce themselves (repository, fixtures, benchmark commands), not slides.
- Care about licensing safety: no October source copied, clear path to keep October RS under their EULA.

**October theme author / agency developer (later adopter, evaluated through the demo)**
- PHP and Laravel developer who builds client sites with October themes and Marketplace plugins; does not write Rust.
- Wants to know in minutes whether a given theme would run, and what to change if not.
- Judges the result by whether a familiar theme folder renders the same pages with the same URLs.

**Project team (builders of the PoC)**
- The user plus the agent team defined in `.claude/agents/`, working through the FDD pipeline.
- Need each feature specified with contract items that can be verified automatically.
- Work on macOS (Apple silicon) with a local October v4 install as the reference system.

### Behavioral Profile

All three groups read evidence before prose: a passing test, a diff, a command they can run. None of them accept a claim about October behavior without a source (October documentation or a local capture). All of them treat the official October demo theme and October's source code as off-limits for the repository.

## 4. Objectives

**Prove theme portability** — Metric: 100% of reference fixtures for in-scope behaviors in `tests/fixtures/` match October RS output after the normalizations listed in `docs/qa/test-plan.md`, and `themes/demo/` renders all of its pages on both October v4 and October RS with zero edits to theme files.

**Report what does not port** — Metric: `compat:check` produces the expected report for 100% of cases in `tests/fixtures/compat/`; every finding carries file, line, construct and reason; a full run on a theme of 200 files completes in under 2 seconds on the benchmark machine.

**Keep the theme workflow** — Metric: an edit to any theme file is visible on the next request within 1 second, with no rebuild or restart, in 10 out of 10 manual trials recorded in the QA report.

**Produce credible performance evidence** — Metric: a second person reproduces the benchmark from `benchmarks/README.md` alone, and their median requests per second for each cell of the matrix (2 editions × 1, 2 and 3 pods × 4 pages × 3 concurrency levels) is within 10% of the published figure on comparable hardware; scaling efficiency from 1 to 3 pods is reported for both editions. No speedup target is set in advance; the result is published as measured.

**Prove both editions behave the same when scaled** — Metric: the end-to-end suite passes 100% of its checks for both editions at 1, 2 and 3 pods, including 50 consecutive contact form submissions without a single CSRF or session failure.

**Be ready to show while the topic is fresh** — Metric: all six PoC deliverables (theme loader, routing, template translation, component and AJAX handler, `compat:check`, benchmark) pass their contracts within 7 weeks of the start of F01, targeting the window around Laravel Rust's stable release.

## 5. User Stories

### F01. Project Foundation and Server
- As a project developer, I want one command (`./scripts/init.sh`) to build and start October RS so that every agent and evaluator runs the same server the same way
- As a project developer, I want the port, theme folder and database path to come from environment variables with defaults so that local runs and the benchmark machine need no code changes
- As a project developer, I want the SQLite database migrated and seeded on start so that the demo components always have data
- As a project developer, I want the quality gates (format, lint, tests, dependency policy) to run with one command each so that no feature is declared done with a failing gate
- As the October team, I want the repository to show that Laravel Rust is used only through one adapter module so that I can see how exposed the project is to framework changes

### F02. Theme Loader
- As a theme author, I want October RS to read my theme folder in October's layout (`layouts/`, `pages/`, `partials/`, `content/`, `assets/`) so that I do not reorganize anything
- As a theme author, I want my `.htm` files with one, two or three sections split by `==` to be read exactly as October reads them so that settings, code and markup land in the right place
- As a theme author, I want to edit a file and see the change on the next request so that I keep my usual workflow
- As a theme author, I want a malformed settings section to produce an error with the file and line so that I can fix it quickly
- As the system, I want to refuse any file path that resolves outside the theme folder so that a request or template cannot read arbitrary files

### F03. Template Translator
- As a theme author, I want October's Twig tags (`{% partial %}`, `{% component %}`, `{% content %}`, `{% page %}`, `{% placeholder %}`, `{% put %}`, `{% framework %}`, `{% styles %}`, `{% scripts %}`, `{% flash %}`) to work unchanged so that my markup renders on October RS
- As a theme author, I want common Twig-only syntax (`for key, value in map`, `is empty`, `|raw`, `{% verbatim %}`) to be translated automatically so that small dialect differences do not break my pages
- As a theme author, I want any template error to point at my original file and line, not at translated code, so that I can fix it without knowing MiniJinja exists
- As the system, I want every construct the translator cannot handle to be returned as a diagnostic so that `compat:check` and the renderer report it consistently

### F04. Page Routing
- As a theme author, I want each page's `url` setting to become a route, including parameters like `/blog/:slug`, so that my site keeps its URLs
- As a theme author, I want optional parameters, defaults and regular-expression constraints (`:page?1`, `:id|^[0-9]+$`) to behave as in October so that pagination and detail pages work
- As a theme author, I want two pages with the same URL pattern to be reported when the theme loads so that I do not get the wrong page silently
- As a theme author, I want a request that matches no page to render my theme's 404 page (`url = "/404"`) with status 404 so that visitors see my design
- As a project developer, I want `october-rs routes` to list every page, its pattern and its parameters so that routing can be checked without a browser

### F05. Page Rendering
- As a theme author, I want a page to render inside its layout, with `{% page %}` placing the page body, so that my layouts work unchanged
- As a theme author, I want placeholders in the layout to receive content from `{% put %}` blocks in the page, with default content when nothing is put, so that per-page scripts and sidebars work
- As a theme author, I want partials with variables and content blocks to render as in October so that reusable markup works
- As a theme author, I want `|page`, `|theme`, `|media` and the `this.page`, `this.param`, `this.layout`, `this.theme` globals to produce the same values as in October so that links and assets resolve
- As a visitor, I want every variable printed in a page to be HTML-escaped unless the theme explicitly marks it raw so that the site is not open to script injection
- As the system, I want template errors to show file and line in debug mode and a generic error page in production mode so that internal paths never leak

### F06. Reference Twin Plugin for October v4
- As the QA engineer, I want a small October v4 plugin, written by us, that provides the same `blogPosts`, `blogPost` and `contactForm` components with the same properties so that the demo theme runs on October v4 for fixture capture
- As the QA engineer, I want the twin to read the same SQLite tables as October RS so that both runtimes render the same data
- As the October team, I want the twin to use only October's public plugin API so that it shows how the same theme runs on both editions

### F07. Components
- As a theme author, I want to declare `[blogPosts]` and `[blogPost]` in a page's settings section with properties so that I configure them exactly as in October
- As a theme author, I want property values that reference URL parameters (`pageNumber = "{{ :page }}"`) to resolve from the current request so that pagination and detail pages work
- As a theme author, I want `{% component "blogPosts" %}` to render the component's default markup, and my theme's `partials/blogPosts/default.htm` to override it, so that I control the look
- As a theme author, I want variables the component exposes (`posts`, `post`) to be available in my page markup so that I can write custom loops
- As a visitor, I want a blog post URL with an unknown slug to return the theme's 404 page so that broken links behave normally

### F08. AJAX Framework
- As a theme author, I want `{% framework %}` to include the AJAX client so that `data-request` attributes work in my pages
- As a visitor, I want the contact form (`data-request="contactForm::onSubmit"`) to submit without a page reload and show the result so that the site feels responsive
- As a theme author, I want handler responses to update the partials I name in `data-request-update` and to show flash messages so that my existing markup works
- As a visitor, I want invalid input to show field errors without losing what I typed so that I can correct it
- As the system, I want every AJAX request to pass a CSRF check and a handler-name allow-list so that the endpoint cannot be abused

### F09. compat:check
- As a theme author, I want `october-rs compat:check <theme>` to list every construct that will not run, with file, line and reason, so that I know the cost of moving before I try
- As a theme author, I want PHP code sections reported as unsupported with a plain explanation so that I know which pages depend on PHP
- As a theme author, I want constructs that October RS rewrites automatically to be listed separately from those that fail so that I can trust the green ones
- As a project developer, I want a JSON output and meaningful exit codes so that the check runs in CI

### F10. Demo Theme
- As the October team, I want a demo theme that looks like a real client site so that the video and benchmark show a believable workload
- As the QA engineer, I want the demo theme to exercise every in-scope feature (layouts, partials, placeholders, content, both components, the AJAX form, URL parameters, a 404 page) so that one theme proves the whole PoC
- As a theme author, I want the demo theme to render identically on October v4 and October RS so that the comparison is fair

### F11. Benchmark and Results Page
- As the October team, I want a benchmark that compares October v4 and October RS in the same local Kubernetes cluster, on the same theme and data, so that the numbers mean something
- As a reader, I want every result to list hardware, versions, settings and exact commands so that I can reproduce it
- As the project, I want a static results page generated from the raw results so that the numbers in the video and the proposal come from one source
- As the October team, I want each edition measured at 1, 2 and 3 pods with the same resources per pod so that I can see how each one scales horizontally

### F12. Local Kubernetes Environment
- As the project, I want one command to create a local k3d cluster with a registry, ingress and MariaDB so that every test and benchmark runs on the same setup
- As the project, I want versioned images of both editions (tagged with the commit) built from the versions pinned in `mise.toml` so that what runs in the cluster matches what was tested natively
- As the project, I want one command to deploy either edition with exactly 1, 2 or 3 pods so that the scaling experiment is controlled
- As the October team, I want the October v4 image to stay in the local registry only so that October's licensed code is never distributed

### F13. E2E Suite on Kubernetes
- As the QA engineer, I want the end-to-end suite to run against each edition at 1, 2 and 3 pods so that behavior is proven under load balancing, not only on one process
- As the QA engineer, I want the contact form submitted repeatedly across replicas so that sessions and CSRF are proven to work with any pod serving the request
- As the October team, I want one report comparing both editions page by page at each pod count so that I see parity and stability together

### F14. Twig Coverage for October v4 Themes
- As a theme author, I want Twig's `? :`, `?:`, `??`, `..` operators and `{% do %}` to work unchanged so that common v4 markup needs no rewrite
- As a theme author, I want the `resources` component to inject my CSS, JS, variables and headers as on October so that layouts that declare it render
- As a theme author, I want `|md_safe` so that Markdown from visitors renders without their HTML

## 6. Functionalities

### F01. Project Foundation and Server

**Provides:**
- Configured theme folder path, served by the running HTTP server through the framework adapter (used by F02)
- SQLite schema and seed data for `demo_posts` and `demo_messages` (used by F06)
- Database connection and `demo_posts` data (used by F07)
- Container-ready server configuration: `DATABASE_URL` (SQLite or MariaDB), shared `APP_KEY`, migrate and seed commands that run on MariaDB (used by F12)

**Capabilities:**
- Cargo workspace with two crates: `october-rs` (library) and `october-rs-cli` (binary `october-rs`).
- Cargo workspace in `rust/` (ADR 0016); Rust toolchain (1.99 or later), PHP, Node and Cargo tools pinned in the root `mise.toml` (ADR 0017); `laravel-rust` pinned to an exact version (`=0.x.y`, the latest beta at F01 start; 0.1.5 at the time of writing).
- Only `rust/crates/october-rs/src/framework/` imports Laravel Rust (ADR 0003).
- Configuration from environment: `OCTOBER_RS_PORT` (default 8080), `OCTOBER_RS_THEME` (default `themes/demo`), `OCTOBER_RS_DATABASE` (default `storage/october-rs.sqlite`), and Laravel Rust's own variables (ADR 0021): `DATABASE_URL` (`sqlite://…` natively, set by `init.sh` from `OCTOBER_RS_DATABASE`; `mysql://…` for MariaDB, ADR 0019), `APP_KEY` (session cookie and CSRF key shared by all replicas, ADR 0020), `APP_ENV`/`APP_DEBUG`, `APP_URL`, `SERVER_HOST`/`SERVER_PORT` (set by `init.sh` from `OCTOBER_RS_PORT`), `SESSION_DRIVER=cookie`.
- `laravel-rust = "=0.1.5"` with `default-features = false` and features `database-sqlite`, `database-mysql`; MiniJinja 3 is a direct dependency (ADR 0006, ADR 0021).
- Database drivers: SQLite for native development and MySQL/MariaDB for the cluster, through Laravel Rust's `database-sqlite` and `database-mysql` features; migrations and seed run on both; list queries always order by a unique tiebreaker (`published_at desc, id desc`).
- Commands: `october-rs serve`, plus Laravel Rust's console commands on the same binary: `migrate --force`, `db:seed --force`, `key:generate` (ADR 0021). Local MariaDB for development and tests comes from Docker Compose (`compose.yaml`, ADR 0022).
- Schema: `demo_posts` (id, title ≤ 200 chars, slug ≤ 200 chars unique, excerpt ≤ 500 chars, content_html, published_at), `demo_messages` (id, name ≤ 100, email ≤ 254, message ≤ 2000, created_at). Seed: exactly 25 posts with fixed slugs and dates, so a 10-per-page list has 3 pages.
- `./scripts/init.sh` builds in release mode, migrates, seeds and starts the server in the background, writing the PID and log to `.pids/`; `./scripts/stop.sh` stops it; `--clean` also deletes the SQLite file.
- `rust/deny.toml` with license allow-list (MIT, Apache-2.0, BSD-2/3, ISC, Unicode, Zlib, MPL-2.0) and advisory checks.

**Experience:**
- `./scripts/init.sh` prints the URL and returns within 3 minutes on a cold build and 10 seconds on a warm one; `curl http://127.0.0.1:8080/` returns 200 with the demo theme home page once F05 exists, and a plain-text "October RS is running" page before that.
- Startup logs one line per step: configuration (values, with no secrets), migration, seed, listening address.

**Error Handling:**
- Port already in use → process exits with code 1 and "port 8080 is already in use; set OCTOBER_RS_PORT or stop the other process".
- Theme folder missing → exit code 1 and "theme folder not found: <path> (set OCTOBER_RS_THEME)".
- Database path not writable → exit code 1 and "cannot open database at <path>: <reason>".
- `laravel-rust` version mismatch between `Cargo.lock` and the pinned version → build fails; the README explains how to update the pin deliberately.

### F02. Theme Loader

**Consumes:**
- F01: configured theme folder path

**Provides:**
- Parsed theme: layouts, pages, partials and content files, each with settings (key/values and component declarations with properties), code section presence and line range, markup text, and line offsets (used by F04, F05, F09)
- Theme change notifications by file path and modification time (used by F04, F05)

**Capabilities:**
- Reads `layouts/*.htm`, `pages/**/*.htm`, `partials/**/*.htm`, `content/**/*.{htm,md,txt}` and serves `assets/**` as static files.
- Section split by lines consisting of `==` exactly as October documents: one section = markup; two = settings + markup; three = settings + code + markup.
- INI settings: `key = value`, quoted strings, `[componentName]` and `[componentName alias]` sections, `key[] = value` arrays; each key keeps its line number.
- Code sections are stored as text with their line range and never executed (ADR 0011).
- Limits: theme files up to 1 MB each, up to 2,000 template files per theme; larger files are rejected with an error naming the file.
- Runtime reload: each file is parsed once and cached by path and modification time; a changed modification time invalidates that file on the next request; new and deleted files are picked up on the next request.
- Path safety: names from templates (`partials`, `content`) and asset requests are normalized and must resolve inside the theme folder; symlinks pointing outside are refused.

**Experience:**
- No user interface; behavior is observable through rendering (F05), routing (F04), `compat:check` (F09) and `october-rs theme:inspect <file>`, which prints sections, settings with line numbers and component declarations as JSON.

**Error Handling:**
- Malformed INI line → "pages/blog.htm:3: expected `key = value` or `[section]`, found `title blog`".
- File not valid UTF-8 → "partials/card.htm: not valid UTF-8 at byte 812".
- Path escaping the theme folder (`../../etc/passwd`, absolute paths, symlinks out) → request answered 404 (production) and logged as a security event with the requested name.
- File over 1 MB → "pages/huge.htm: 1.4 MB exceeds the 1 MB template limit".

### F03. Template Translator

**Provides:**
- Translated MiniJinja source per template, a line-preserving source map back to the original file, and diagnostics (construct, line, status supported / rewritten / unsupported, reason) (used by F05, F09)

**Capabilities:**
- Pure function: input markup text and file name; output translated text, source map and diagnostics. No I/O.
- Translates, at minimum: `{% partial "name" key=value %}`, `{% content "name" %}`, `{% component "alias" %}`, `{% page %}`, `{% placeholder name %}` and its default-content block form, `{% put name %}…{% endput %}`, `{% framework %}` and `{% framework extras %}`, `{% styles %}`, `{% scripts %}`, `{% flash %}…{% endflash %}` and its type-filtered form, `{% verbatim %}` → `{% raw %}`, `for key, value in map` → map iteration, `is empty` / `is not empty` tests, `|raw` → explicit safe output.
- Exact October argument syntax for each tag comes from `docs/product/parity/twig-tags.md`; cases marked UNVERIFIED there are not implemented until verified.
- Line-preserving: the translated text has the same number of lines as the original, so line numbers map one to one; columns are mapped through the source map.
- Unknown tags produce an `unsupported` diagnostic with line and the tag name; translation never drops text silently.
- Strings, comments (`{# #}`) and raw/verbatim blocks are never rewritten.
- Throughput target: 1 MB of markup translated in under 50 ms on the benchmark machine.

**Experience:**
- `october-rs template:translate <file>` prints the translated source and diagnostics, for debugging and for the demo video.

### F04. Page Routing

**Consumes:**
- F02: parsed pages with their `url` settings and line numbers; theme change notifications

**Provides:**
- Matched page and URL parameter values for a request path; URL generation for a page name plus parameters (used by F05)

**Core Scope:**
- Static segments, required parameters (`:slug`), optional parameters (`:slug?`), optional with default (`:page?1`), regex constraints (`:id|^[0-9]+$`).
- Deterministic match order and conflict detection at load time.
- 404 handling through the theme's `404` page.

**Full Scope additions:**
- Wildcard parameters (`:path*`, `:path?*`) — confirmed by the docs and implemented in F04; trailing slashes are ignored (UNVERIFIED, F06).

**Capabilities:**
- One catch-all route is registered with Laravel Rust; matching happens in the October RS router (ADR 0007), so pages added or changed at runtime need no rebuild.
- Match precedence and parameter rules follow `docs/product/parity/routing.md`.
- URL patterns up to 16 segments and 1,000 pages per theme; matching cost under 20 µs per request at 1,000 pages.
- Conflicts (two pages that would match the same paths) are reported at load with both file names and lines; the server still starts, and the conflict is listed by `october-rs routes` and `compat:check`.
- URL generation (`|page`) fills parameters, drops optional ones that are not given, and fails with a clear error when a required parameter is missing.

**Experience:**
- `october-rs routes` prints a table: page file, URL pattern, parameters (name, optional, default, constraint), conflicts.
- A request for an unmatched path renders the theme's 404 page (the page whose `url` is `/404`, as October documents) with status 404 if the theme has one; otherwise a plain "Page not found" with status 404.

### F05. Page Rendering

**Consumes:**
- F02: parsed layouts, pages, partials and content files with markup and component declarations; theme change notifications
- F03: translated templates, source maps and diagnostics
- F04: matched page and URL parameter values; URL generation for `|page`

**Provides:**
- Render pipeline with per-request context: URL parameters, component declarations with properties, page variables, placeholder buffers, asset lists for `{% styles %}` / `{% scripts %}`, flash messages (used by F07, F08, F10)
- Partial rendering by name with variables (used by F07, F08, F10)

**Capabilities:**
- Render order: the page markup renders first (collecting `{% put %}` content and assets), then its layout renders with the page body at `{% page %}` (ADR 0008).
- Partials: variables passed by keyword; nesting up to 32 levels, beyond which rendering stops with "partial nesting deeper than 32 (possible recursion) at partials/x.htm:4".
- Content blocks: `.htm` rendered as HTML, `.md` converted to HTML, `.txt` escaped.
- Filters: `|page` (page name and parameters → URL), `|theme` (theme asset path → URL under `/themes/<name>/`), `|media` (path → URL under `/storage/app/media/`, no media manager), `|raw`.
- Globals: `this.page` (id, title, description, url and other settings), `this.param` (URL parameters), `this.layout`, `this.theme` (name, and theme settings when present), `this.environment`.
- Autoescape on for all output; raw output only through `|raw` or functions that return safe HTML by design (partials, components, placeholders), each listed in the threat model.
- Pages whose code section exists still render; the code is skipped and one warning is logged per file per process (ADR 0011).
- Debug mode shows an error page with original file, line, a 5-line excerpt and the message; production mode shows a generic 500 page with a request ID and logs the details.

**Experience:**
- A visitor gets the same HTML October v4 produces for the same theme and request, after the normalizations in `docs/qa/test-plan.md`.
- A theme author editing a partial reloads the browser and sees the change.

**Error Handling:**
- Missing partial → debug page "partial \"blog/card\" not found in themes/demo/partials (from pages/blog.htm:14)"; production 500 with request ID.
- Missing layout named in a page → same pattern with "layout \"main\" not found (from pages/home.htm:2)".
- Missing required `|page` parameter → "page \"blog/post\" needs parameter \"slug\" (from partials/post-card.htm:6)".
- Production error output contains no file system paths, stack traces or template source; a test asserts this.

### F06. Reference Twin Plugin for October v4

**Consumes:**
- F01: SQLite schema and seed data (`demo_posts`, `demo_messages`)

**Provides:**
- October v4 plugin `OctoberRs.Demo` with `blogPosts`, `blogPost` and `contactForm` components matching the properties, page variables, default markup and handler names specified for F07 and F08 (used by F07, F08, F11, F12)
- Capture procedure for component and AJAX fixtures on October v4 (used by F07, F08)

**Capabilities:**
- Lives in `php/plugins/octoberrs/demo/` and is linked into the October v4 install at `php/october/plugins/octoberrs/demo`, written by the project team against October's public plugin documentation; it is our code, not October's.
- Installs into a local October v4 through a documented copy or symlink step; no Marketplace publication.
- Reads the demo tables (`demo_posts`, `demo_messages`) through October's configured database connection: the local install's database for native captures, MariaDB (`october_v4` database) in the cluster (ADR 0019).
- Default component markup is identical text in both runtimes, kept in one place and copied by a script, so the two cannot drift.

**Experience:**
- `php/README.md` lists the steps: install October v4 in `php/october/`, link the plugin, point the database at the shared SQLite file, activate `themes/demo`, run the capture script.

### F07. Components

**Consumes:**
- F01: database connection and `demo_posts` data
- F05: render pipeline, URL parameters, component declarations with properties, page variables and partial rendering
- F06: component specification mirrored by the October v4 twin (properties, variables, default markup)

**Provides:**
- Component registry with `blogPosts`, `blogPost` and `contactForm`; component handler lookup by alias and handler name (used by F08, F09, F10)

**Capabilities:**
- `Component` trait and registry (ADR 0009); components registered at startup through the framework adapter.
- Declaration from the settings section: `[blogPosts]` or `[blogPosts posts]` (alias), properties as INI keys; `{{ :param }}` property values resolve from URL parameters.
- `blogPosts`: properties `postsPerPage` (integer 1–50, default 10), `pageNumber` (default 1), `sortOrder` (`published_at desc` default or `published_at asc`), `postPage` (page name used for post links, default `blog/post`, whose URL is `/blog/post/:slug`). Exposes `posts` (title, slug, excerpt, published_at, url) and `pagination` (current page, last page, previous and next URLs). A page number beyond the last page renders an empty list with `pagination.current` set to the requested number.
- `blogPost`: property `slug` (usually `{{ :slug }}`); exposes `post` (title, slug, content_html, published_at); an unknown slug renders the theme's 404 page with status 404.
- `contactForm`: renders the form; handler `onSubmit` is specified in F08.
- Default markup for each component lives in the component; a theme partial at `partials/<alias>/default.htm` overrides it, as October documents.
- Component output and exposed variables follow `docs/product/parity/components.md`.

**Experience:**
- On `/blog`, the visitor sees 10 posts, newest first, with links to `/blog/post/<slug>` and next-page links; `/blog/3` shows posts 21–25; `/blog/post/a-post-that-does-not-exist` shows the 404 page.

### F08. AJAX Framework

**Consumes:**
- F05: render pipeline, partial rendering and flash messages
- F07: component registry and handler lookup by alias and handler name
- F06: capture procedure for AJAX fixtures on October v4, and the twin's `contactForm` handler

**Provides:**
- Working AJAX endpoint and client script for `data-request` interactions, including the contact form behavior (handler, partial update, flash, validation, CSRF) (used by F10, F13)

**Capabilities:**
- Client script injected by `{% framework %}` is the MIT-licensed Larajax client, pinned and vendored unmodified (ADR 0010).
- Wire protocol (request headers, body, response JSON for partial updates, redirects, flash messages and validation errors) follows `docs/product/parity/ajax.md`, built only from documentation and captured responses.
- Handler resolution: `alias::onHandler` targets a component on the current page or its layout; a bare `onHandler` searches page components, then layout components. Handlers in PHP code sections are not available (reported by F09).
- Handler names must match `^on[A-Z][A-Za-z0-9]*$`; anything else is rejected before lookup.
- Request body limit 1 MB; CSRF token required on every AJAX request.
- Sessions, CSRF tokens and flash messages are stored so that any replica can serve the next request, with no sticky sessions (ADR 0020).
- `contactForm::onSubmit`: fields `name` (1–100 chars), `email` (valid address, ≤ 254 chars), `message` (1–2,000 chars). On success: stores a row in `demo_messages`, returns the partial named in `data-request-update` (`contact/result`) and a success flash "Thanks, your message was sent." On failure: returns field errors in October's documented validation format and stores nothing.

**Experience:**
- The visitor fills the form on `/contact`, clicks Send, sees a loading state on the button, then the thank-you partial and flash message, without a page reload.
- With an empty message, the visitor sees "The message field is required." next to the field, keeps the other values, and can resubmit.

**Error Handling:**
- Missing or wrong CSRF token → request rejected with the status October returns in the parity capture, and no row stored; the client shows a generic error flash.
- Unknown handler or component alias → rejected with "handler contactForm::onSend not found" in debug, generic error in production; nothing executed.
- Database write fails → error flash "Your message could not be sent. Please try again."; the error is logged with the request ID; no partial update.
- Body over 1 MB → rejected before parsing.
- A handler panics or times out (5 s) → generic error response; the server keeps serving other requests.

### F09. compat:check

**Consumes:**
- F02: parsed theme with sections, settings and line numbers
- F03: translator diagnostics per template
- F07: component registry (names of supported components)

**Capabilities:**
- `october-rs compat:check <theme-path> [--format text|json] [--strict]`.
- Read-only: reads files, never renders or executes them (ADR 0012).
- Finding statuses: `supported`, `supported-with-rewrite`, `unsupported`; each with `file`, `line`, `construct`, `status`, `reason`, matching the schema in the `october-parity` skill.
- Always reports: PHP code sections (unsupported, with the lifecycle functions found such as `onStart`), unknown tags and filters, components not in the registry, route conflicts, parse errors, files over the size limit.
- Text output groups by status, then file; ends with a summary line ("3 unsupported, 12 rewritten, 41 supported in 18 files").
- Exit codes: 0 no unsupported findings; 2 at least one unsupported (or any rewrite with `--strict`); 1 the check itself failed (unreadable folder).
- Performance: 200 files in under 2 seconds.

**Experience:**
- A theme author runs the command on a theme folder and reads, for each problem, the file and line, what was found and why it cannot run, in plain words that do not require knowing Rust.

### F10. Demo Theme

**Consumes:**
- F05: render pipeline and partial rendering (layouts, partials, placeholders, content, filters)
- F07: component registry with `blogPosts`, `blogPost` and `contactForm`
- F08: working AJAX endpoint and client script for the contact form

**Provides:**
- `themes/demo/` and its pages with expected content, used as the shared workload (used by F11, F12, F13)

**Capabilities:**
- Original design by the staff designer (no October or Laravel brand assets), documented in `docs/design/`; WCAG 2.2 AA; system font stack or one self-hosted font; no CSS or JS framework beyond the AJAX client.
- Pages: home (`/`), about (`/about`, content block), blog list (`/blog/:page?1`), blog post (`/blog/post/:slug`), contact (`/contact`, AJAX form), 404. The post URL sits under `/blog/post/` so it never competes with the list's optional page parameter.
- One layout with placeholders for page scripts and a sidebar; at least 4 partials, one nested two levels deep; one page using `{% put %}`.
- No PHP code sections in pages that are rendered in the benchmark; one deliberately unsupported page (`pages/legacy.htm` with `function onStart()`) exists to demonstrate `compat:check`, and is excluded from the benchmark.
- Renders identically on October v4 (with the F06 twin) and October RS after normalizations.

**Experience:**
- A visitor sees a believable small-business site with a blog and a contact form; every page loads with no console errors.

### F11. Benchmark and Results Page

**Consumes:**
- F06: October v4 plugin `OctoberRs.Demo`, so the same theme runs on October v4
- F10: `themes/demo/` and its pages
- F12: running cluster with either edition deployed at 1, 2 or 3 pods, ingress hosts, seeded MariaDB, deploy and seed scripts

**Capabilities:**
- Runs in the local k3d cluster from F12 (ADR 0018); ADR 0014's native setup is superseded.
- Matrix: 2 editions × 1, 2 and 3 pods × 4 pages (`/` static, `/blog` database list, `/blog/post/<fixed slug>` database detail with parameter, `/about` partials and content) × concurrency 10, 50 and 100 × 3 runs; 10 s warm-up and 30 s measured per run; about 2.5 hours in total.
- Fairness: one edition deployed at a time (the other scaled to 0); identical per-pod resources (1 CPU, 1 GiB, requests = limits; the PHP pod's nginx sidecar counts inside that budget); same ingress, same MariaDB, same seed reset before each edition; no HPA.
- Load generator: `oha` as a Kubernetes Job on the server node, never on an app node, hitting the edition's ingress host.
- Per cell: median requests per second, p50 and p99 latency, error rate, CPU and memory per pod (metrics-server, sampled every 5 s); derived scaling efficiency = RPS(n pods) / (n × RPS(1 pod)).
- Raw results stored as JSON in `benchmarks/results/<date>-k3d/`; `benchmarks/results/<date>-k3d.md` records the Mac mini (model, CPU, memory), Docker engine and VM size, k3d/k3s/Traefik/MariaDB versions, both image tags, all language versions from `mise.toml`, and the exact commands.
- `benchmarks/site/index.html`, generated from the JSON, shows per page: requests per second and p99 by pod count for both editions, and scaling efficiency; labeled "local k3d cluster on a Mac mini"; no number typed by hand.
- Any run with errors above 0.1% of requests is marked invalid and not published.

**Experience:**
- One command (`mise run bench`, wrapping `benchmarks/run.sh`) deploys each edition at each pod count, runs the matrix, collects results and regenerates the results page; a second person follows `benchmarks/README.md` without asking questions.

### F12. Local Kubernetes Environment

**Consumes:**
- F01: container-ready server configuration (database URL, shared session/CSRF key, migrate and seed on MariaDB)
- F06: October v4 plugin `OctoberRs.Demo`
- F10: `themes/demo/`

**Provides:**
- Running cluster with either edition deployed at a chosen pod count (1, 2 or 3), ingress hosts `php.octoberbench.localhost` and `rust.octoberbench.localhost`, seeded MariaDB, and the `cluster`, `build`, `deploy` and `seed` scripts (used by F11, F13)

**Capabilities:**
- Pattern from the project owner's `devops-app-api` setup (ADR 0018): k3d cluster `octoberbench` with 1 server and 3 agents, k3d registry on port 5050, Traefik ingress and metrics-server from k3s, local-path storage, Kustomize base + overlays in `deploy/k8s/` (`base/db`, `base/php`, `base/rust`, `base/load`, `overlays/php`, `overlays/rust`).
- Tools from `mise.toml`: k3d, kubectl, helm (ADR 0017). Docker VM of at least 8 CPUs and 12 GB, checked before creating the cluster with `docker info`: `NCPU ≥ 8` and `MemTotal ≥ 11 GiB` (Docker Desktop set to 12 GB reports about 11.7 GiB because the VM kernel keeps a share).
- Images: `php/Dockerfile` (PHP-FPM with the PHP version from `mise.toml`, OPcache on, debug off, nginx sidecar image pinned by digest) and `rust/Dockerfile` (multi-stage with the Rust version from `mise.toml`); tag = short commit hash plus `-dirty` when the tree has changes; never `latest`. `scripts/k8s/check-versions.sh` fails when a Dockerfile's language version differs from `mise.toml`.
- The October v4 image contains October CMS and is pushed only to `k3d-octoberbench-registry:5050`; the build script refuses any other registry.
- Workloads: Deployments with requests = limits (1 CPU, 1 GiB per pod), readiness, liveness and startup probes, `topologySpreadConstraints` one pod per agent node, non-root `securityContext` with `capabilities.drop: [ALL]` and `seccompProfile: RuntimeDefault`, `automountServiceAccountToken: false`.
- MariaDB StatefulSet on the server node with databases `october_v4` and `october_rs`; credentials and the two `APP_KEY`s (October v4 and October RS) generated with `openssl rand` and created as Secrets directly in the cluster, never printed or written to files (ADR 0019, ADR 0020).
- Scripts: `scripts/k8s/cluster.sh up|down|status`, `scripts/k8s/build.sh php|rust|all`, `scripts/k8s/deploy.sh php|rust 0|1|2|3`, `scripts/k8s/seed.sh`; mise tasks `k8s:up`, `k8s:down`, `k8s:build`, `k8s:deploy`, `k8s:seed`. All idempotent.

**Experience:**
- `mise run k8s:up` creates the registry, cluster, namespaces, MariaDB and secrets in under 10 minutes the first time and reports what exists when run again.
- `scripts/k8s/deploy.sh rust 3` scales the PHP edition to 0, rolls out 3 Rust pods on 3 different agent nodes within 2 minutes, and `curl -sf http://rust.octoberbench.localhost/` returns the demo home page.

**Error Handling:**
- Docker VM below 8 CPUs or 12 GB → "Docker has 4 CPUs / 8 GB; the benchmark cluster needs at least 8 CPUs / 12 GB" and exit 1, nothing created.
- Rollout not ready within 180 s → prints `kubectl describe` and the last 50 log lines of the failing pod, exit 1; no `|| true`.
- Push target other than the local k3d registry → refused before building.
- Existing Secrets are kept on re-run (passwords never rotated under a database that already uses them).
- `cluster.sh down` lists exactly what will be deleted (cluster, registry, volumes with MariaDB data) and asks for confirmation.

### F13. E2E Suite on Kubernetes

**Consumes:**
- F12: running cluster, ingress hosts, deploy and seed scripts
- F10: demo theme pages and their expected content
- F08: contact form AJAX behavior (handler, partial update, flash, validation, CSRF)

**Capabilities:**
- `tests/e2e/`: HTTP checks plus Playwright, run against each edition at 1, 2 and 3 pods (6 runs), reseeding before each run.
- Checks per run: every demo page returns its status (200, 404 page with 404); rendered HTML equal between editions after the normalizations in `docs/qa/test-plan.md`; 50 consecutive contact form submissions all succeed and create exactly 50 rows; a request without a valid CSRF token is rejected; validation errors and flash messages appear; no browser console errors; axe reports no serious or critical violations.
- Load-balancing check: at 2 and 3 pods, pod logs show that every pod served requests during the run, so the session and CSRF checks really crossed replicas.
- Report: `tests/e2e/reports/<date>/report.md` and `report.json` with a table edition × pod count × check.

**Experience:**
- `mise run e2e` runs the six combinations in about 15 minutes and prints a pass/fail table; a failure prints the check, edition, pod count, and the request and response that failed.

### F14. Twig Coverage for October v4 Themes

**Consumes:**
- F03: expression rewrite and tag translation
- F07: component registry and run model
- F09: findings for what is still unsupported

**Capabilities:**
- Operators rewritten for MiniJinja with Twig's precedence: `c ? a : b`, `c ? a`, `a ?: b`, `a ?? b` (no error when a parent is undefined), `a..b` (inclusive range).
- `{% do expr %}` passes through (MiniJinja supports it).
- `[resources]` (October CMS component): `css[]`, `js[]`, `module[]` are linked through `{% styles %}`/`{% scripts %}` from the theme's `assets/css|js/`, once each; `vars[name]` sets page variables (plain text or `{{ :param }}`); `headers[Name]` sets response headers (not `Set-Cookie`, `Content-Length`, `Transfer-Encoding`, `Connection`, `Host`, `X-Request-Id`). `less[]`/`scss[]` and other Twig inside `vars` are reported unsupported.
- `|md_safe`: Markdown with raw HTML escaped.
- Divergence, documented: October bundles `css`/`js` into one combined file; October RS links each file.

**Experience:**
- `compat:check` on October's v4 demo theme reports the operators and `{% do %}` as rewritten and `resources` as available; what remains unsupported is Tailor, PHP code, `ajaxPartial` and a few filters.

## 7. Out of Scope

**Content management**
- The backend / admin area, backend users and permissions
- Tailor blueprints and content modelling
- Media manager (the `|media` filter only builds URLs)

**Extensibility**
- Plugins and the plugin model (compiled crates plus a WASM tier is sketched in ADR 0015 only)
- Marketplace, Update Gateway integration and license checks
- Any component other than `blogPosts`, `blogPost` and `contactForm`

**PHP compatibility**
- Executing PHP code sections, page lifecycle functions or handlers defined in PHP
- Running existing October PHP plugins

**Platform features**
- Multisite, translations and localized URLs
- The `{% cache %}` tag and template output caching beyond parse caching
- User accounts, sessions beyond what CSRF needs, and authentication
- Production deployment, hosting and Laravel Cloud setup (container images exist only for the local k3d cluster)
- Autoscaling (HPA), Prometheus/Grafana, ingress TLS and NetworkPolicies in the local cluster

**Public launch**
- Public repository, waitlist page and public posts (the repository stays private until the October team answers)
- The demo video's production (it is recorded from the finished PoC, outside the FDD pipeline)

## 8. Dependency Graph

| # | Feature | Priority | Dependencies |
|---|---------|----------|--------------|
| F01 | Project Foundation and Server | 1 | None |
| F02 | Theme Loader | 1 | F01 |
| F03 | Template Translator | 1 | F01 |
| F04 | Page Routing | 1 | F02 |
| F05 | Page Rendering | 1 | F02, F03, F04 |
| F06 | Reference Twin Plugin for October v4 | 1 | F01 |
| F07 | Components | 1 | F01, F05, F06 |
| F08 | AJAX Framework | 1 | F05, F06, F07 |
| F09 | compat:check | 1 | F02, F03, F07 |
| F10 | Demo Theme | 1 | F05, F07, F08 |
| F12 | Local Kubernetes Environment | 1 | F01, F06, F10 |
| F11 | Benchmark and Results Page | 1 | F06, F10, F12 |
| F13 | E2E Suite on Kubernetes | 1 | F08, F10, F12 |
| F14 | Twig Coverage for October v4 Themes | 2 | F03, F07, F09 |

### Foundation Features
These features set up shared project infrastructure. In a greenfield project they must be implemented sequentially before or alongside any feature that depends on them:
- **F01 Project Foundation and Server** — Cargo workspace, pinned toolchain and Laravel Rust version, the `framework` adapter module, configuration, SQLite migrations and seed, `init.sh`/`stop.sh`, quality gates and `deny.toml`

### Execution Waves
Features within the same wave can be built in parallel. A wave starts only after every feature in earlier waves is complete.

**Note:** Foundation features (see "Foundation Features" above) cannot run in parallel in a greenfield project even if they appear together in a wave — they share scaffolding files and must be implemented sequentially until the base is in place.

- **Wave 1**: F01
- **Wave 2**: F02, F03, F06
- **Wave 3**: F04
- **Wave 4**: F05
- **Wave 5**: F07
- **Wave 6**: F08, F09
- **Wave 7**: F10, F14
- **Wave 8**: F12
- **Wave 9**: F11, F13

### Priority levels
- **1** = Essential — product does not work without it
- **2** = Important — significant value addition
- **3** = Desirable — incremental improvement

```mermaid
graph TD
  F01[Foundation] --> F02[Theme Loader]
  F01 --> F03[Translator]
  F01 --> F06[v4 Twin]
  F01 --> F07[Components]
  F02 --> F04[Routing]
  F02 --> F05[Rendering]
  F03 --> F05
  F04 --> F05
  F05 --> F07
  F06 --> F07
  F05 --> F08[AJAX]
  F06 --> F08
  F07 --> F08
  F02 --> F09[compat:check]
  F03 --> F09
  F07 --> F09
  F05 --> F10[Demo Theme]
  F07 --> F10
  F08 --> F10
  F01 --> F12[K8s Env]
  F06 --> F12
  F10 --> F12
  F06 --> F11[Benchmark]
  F10 --> F11
  F12 --> F11
  F08 --> F13[E2E K8s]
  F10 --> F13
  F12 --> F13
```

## 9. Acceptance Criteria

### F01. Project Foundation and Server
- [ ] `./scripts/init.sh` builds, migrates, seeds and starts the server; `curl -sf http://127.0.0.1:8080/` succeeds within 10 seconds on a warm build
- [ ] `./scripts/stop.sh` stops the process; `./scripts/stop.sh --clean` also removes `storage/october-rs.sqlite`
- [ ] With `DATABASE_URL` pointing at a MariaDB database, `october-rs migrate --force` and `october-rs db:seed --force` create the same tables and the same 25 posts as on SQLite
- [ ] Setting `OCTOBER_RS_PORT=8090` makes the server listen on 8090
- [ ] Starting with a missing theme folder exits with code 1 and "theme folder not found: <path> (set OCTOBER_RS_THEME)"
- [ ] Starting while the port is taken exits with code 1 and names the port
- [ ] After seeding, `demo_posts` holds exactly 25 rows and `demo_messages` is empty
- [ ] `grep -r "laravel::" rust/crates --include=*.rs` finds matches only under `rust/crates/october-rs/src/framework/`
- [ ] `laravel-rust` appears in `rust/crates/october-rs/Cargo.toml` with an exact `=` version
- [ ] `./scripts/gates.sh` passes: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check`, run in `rust/`

### F02. Theme Loader
- [ ] Files with one, two and three sections are split into settings, code and markup as the theme-file-format parity cases specify
- [ ] Every settings key reports its original line number; a component section `[blogPosts posts]` yields component `blogPosts` with alias `posts`
- [ ] A malformed INI line produces an error naming the file and line
- [ ] A non-UTF-8 file produces an error naming the file and byte offset
- [ ] A file over 1 MB is rejected with an error naming its size and the limit
- [ ] Editing a template changes what the next lookup returns; a page added or deleted appears in or leaves the page listing within one relist interval, without restart (the HTTP-level checks of the same behavior are in F04, F05 and the cross-feature criteria)
- [ ] Requests for `../`, encoded `..%2f`, absolute paths and symlinks that leave the theme folder return 404 and log a security event
- [ ] Property tests over random section/INI input never panic

### F03. Template Translator
- [ ] Each tag in the Capabilities list translates and renders to the output its parity case specifies
- [ ] The translated text has exactly as many lines as the input for every file in `themes/demo/` and `tests/fixtures/`
- [ ] A MiniJinja error inside a translated tag reports the original file and line
- [ ] An unknown tag `{% spaceless %}` produces an `unsupported` diagnostic with its line and leaves surrounding text intact
- [ ] Tag-like text inside strings, `{# comments #}` and `{% verbatim %}` blocks is not rewritten
- [ ] `for key, value in map`, `is empty`, `is not empty` and `|raw` render as in October for their fixtures
- [ ] Translating 1 MB of markup takes under 50 ms in the benchmark test

### F04. Page Routing
- [ ] Each routing parity case (static, required, optional, default, regex) returns the expected page and parameter values
- [ ] Two pages with the same pattern are reported at load with both files and lines, and appear as conflicts in `october-rs routes`
- [ ] An unmatched path renders the page whose `url` is `/404` with status 404; without that page, plain "Page not found" with status 404
- [ ] `{{ 'blog/post'|page({ slug: 'hello' }) }}` produces `/blog/post/hello`; omitting `slug` produces the missing-parameter error
- [ ] A new page file is routable on the next request without restart
- [ ] Matching benchmark: under 20 µs per request with 1,000 pages

### F05. Page Rendering
- [ ] Every rendering fixture (layout with `{% page %}`, placeholders with and without `{% put %}`, partial with variables, nested partials, content `.htm`/`.md`/`.txt`) matches its October v4 capture after normalization
- [ ] `|page`, `|theme`, `|media` and the `this.*` globals produce the captured values
- [ ] `{{ '<script>' }}` renders escaped; `{{ html|raw }}` renders unescaped
- [ ] Partial recursion stops at 32 levels with the documented error
- [ ] A page with a PHP code section renders its markup and logs exactly one warning per file per process
- [ ] In production mode, a template error returns 500 with a request ID and the body contains no file path, line excerpt or stack trace
- [ ] In debug mode, the same error shows the original file, line and a 5-line excerpt

### F06. Reference Twin Plugin for October v4
- [ ] Following `php/README.md` on a clean October v4 install activates the plugin and `themes/demo` with no edits to theme files
- [ ] The twin's `blogPosts` on `/blog` shows the same 10 posts in the same order as October RS
- [ ] Component default markup files are byte-identical between the twin and October RS (checked by a script in CI)
- [ ] The plugin contains no code copied from October CMS (reviewed and recorded in `php/plugins/octoberrs/demo/README.md`)

### F07. Components
- [ ] `/blog` lists 10 posts newest first; `/blog/2` lists posts 11–20; `/blog/3` lists posts 21–25
- [ ] `/blog/4` renders an empty list with `pagination.current` equal to 4
- [ ] `postsPerPage = 0` or `51` fails at page load with an error naming the page, line and allowed range
- [ ] `/blog/post/<seeded slug>` renders that post; an unknown slug renders the 404 page with status 404
- [ ] A theme file at `partials/blogPosts/default.htm` replaces the component's default markup
- [ ] `{% for post in posts %}` in page markup iterates the component's posts
- [ ] Component fixtures match their October v4 captures (with the F06 twin) after normalization

### F08. AJAX Framework
- [ ] `{% framework %}` outputs the client script tag; `{% framework extras %}` outputs the extras as the parity case specifies
- [ ] A valid contact submission stores one row, returns the `contact/result` partial and the flash "Thanks, your message was sent."
- [ ] An empty message returns a field error for `message`, stores nothing, and the form keeps the other values
- [ ] A request without a valid CSRF token is rejected and stores nothing
- [ ] Handler names `onsubmit`, `on-Submit` and `__construct` are rejected before lookup; `contactForm::onSend` returns the not-found error
- [ ] A 2 MB body is rejected before parsing
- [ ] Request and response pairs match the AJAX fixtures captured from October v4 after normalization
- [ ] In a Playwright test, the contact page submits without a full page reload

### F09. compat:check
- [ ] Every case in `tests/fixtures/compat/` produces exactly its `expected-report.json`
- [ ] A page with `function onStart()` is reported `unsupported` with the line of the code section and the reason
- [ ] An unknown component `[rainlabUser]` is reported `unsupported` with the settings line
- [ ] Route conflicts from F04 appear as findings
- [ ] Exit code is 0 for `themes/demo/` without `pages/legacy.htm`, 2 with it, 1 for a missing folder
- [ ] `--format json` output validates against the schema in the `october-parity` skill
- [ ] 200 generated files are checked in under 2 seconds

### F10. Demo Theme
- [ ] All pages in the Capabilities list render with status 200 (404 page with 404) on October RS and on October v4
- [ ] Rendered HTML matches between October v4 and October RS for every page after normalization
- [ ] Automated accessibility check (axe through Playwright) reports no serious or critical violations on any page
- [ ] No browser console errors on any page
- [ ] `compat:check themes/demo` reports exactly one unsupported file: `pages/legacy.htm`
- [ ] The design-critic review is recorded in `docs/design/` with no blocking issues

### F11. Benchmark and Results Page
- [ ] `mise run bench` runs the full matrix (2 editions × 1, 2, 3 pods × 4 pages × concurrency 10, 50, 100 × 3 runs) and writes raw JSON for every cell
- [ ] During each edition's runs, the other edition has 0 pods and every app pod has requests = limits of 1 CPU and 1 GiB
- [ ] The load generator pod runs on the server node in every run
- [ ] The results Markdown lists the Mac mini, Docker VM size, cluster component versions, image tags, `mise.toml` versions and the exact commands
- [ ] `benchmarks/site/index.html` is regenerated from the JSON, shows scaling efficiency for both editions, and contains no hand-typed figures (checked by regenerating and diffing)
- [ ] Runs with more than 0.1% errors are marked invalid and excluded from the page
- [ ] A second full run on the same machine reproduces each median requests per second within 10%, and the results show both runs' latency medians

### F12. Local Kubernetes Environment
- [ ] On the benchmark machine (Docker Desktop at 12 CPUs, `MemTotal` 12,526,043,136 bytes) the sizing check passes
- [ ] `mise run k8s:up` on a machine without the cluster creates registry, cluster (1 server, 3 agents), namespaces, MariaDB and Secrets; running it again changes nothing and reports what exists
- [ ] With a Docker VM reporting fewer than 8 CPUs or less than 11 GiB `MemTotal`, `k8s:up` exits 1 with the sizing message and creates nothing
- [ ] `scripts/k8s/build.sh all` builds both images tagged with the short commit hash (plus `-dirty` when applicable) and pushes them only to `k3d-octoberbench-registry:5050`
- [ ] `scripts/k8s/check-versions.sh` fails when a Dockerfile's PHP or Rust version differs from `mise.toml`
- [ ] `scripts/k8s/deploy.sh php 3` and `deploy.sh rust 3` each produce 3 ready pods on 3 different agent nodes within 180 s, with the other edition at 0 pods
- [ ] Both ingress hosts return the demo home page with status 200
- [ ] `kubectl get cm -A -o yaml` and `git grep -i -E 'password|secret'` in `deploy/` find no credentials
- [ ] Deleting the MariaDB pod keeps the seeded data
- [ ] `mise run k8s:down` names what it will delete and deletes nothing without confirmation

### F13. E2E Suite on Kubernetes
- [ ] `mise run e2e` runs both editions at 1, 2 and 3 pods and writes `report.md` and `report.json`
- [ ] Every demo page returns the expected status on both editions at every pod count
- [ ] Rendered HTML matches between editions after normalization at every pod count
- [ ] 50 consecutive contact form submissions succeed at 1, 2 and 3 pods on both editions and create exactly 50 rows each time
- [ ] At 2 and 3 pods, every pod's log shows requests served during the run
- [ ] A submission without a valid CSRF token is rejected on both editions
- [ ] Playwright reports no console errors and axe reports no serious or critical violations on any page

### F14. Twig Coverage for October v4 Themes
- [ ] `c ? a : b`, `c ? a`, `a ?: b`, `a ?? b` and `a..b` render as in Twig, including `missing.deep ?? 'x'` without an error
- [ ] `{% do %}` is translated as a shared tag
- [ ] A page with `[resources]` links its `css[]`, `js[]` and `module[]` files once each, exposes `vars[...]` (plain and `{{ :param }}`) and sends `headers[...]`
- [ ] `headers[Set-Cookie]` is refused, and `less[]` or Twig other than `{{ :param }}` in `vars` is reported unsupported by `compat:check`
- [ ] `|md_safe` escapes raw HTML
- [ ] `compat:check` on October's v4 demo theme reports no unsupported operator or `{% do %}` finding and no `resources` finding

### Cross-Feature Integration
- [ ] The theme folder configured in F01 is the one F02 loads, and changing `OCTOBER_RS_THEME` loads another theme
- [ ] Pages, settings and line numbers parsed by F02 drive routes in F04 and rendering in F05; a settings change to a page's `url` changes routing on the next request; adding a page makes its URL respond without restart and deleting it makes the URL return 404
- [ ] A theme change notification from F02 invalidates the cached translation used by F05, so an edited partial renders its new content on the next request
- [ ] Parse errors and code sections recorded by F02 appear as F09 findings with the same file and line
- [ ] Translated templates and source maps from F03 are what F05 renders, and an error in F05 reports the line F03's source map gives
- [ ] Matched parameters from F04 appear in `this.param` in F05 and in `{{ :param }}` component properties in F07
- [ ] The `demo_posts` seed from F01 is what both F07 (October RS) and F06 (October v4 twin) display
- [ ] Component handlers registered in F07 are the only handlers F08 can invoke
- [ ] The partial named in `data-request-update` is rendered by F05's pipeline and matches a normal render of the same partial
- [ ] URL parameters and component declarations from F05's request context reach F07 components (`pageNumber = "{{ :page }}"` on `/blog/2` yields page 2)
- [ ] AJAX request and response fixtures captured with the F06 procedure are the ones F08's golden tests compare against
- [ ] The F06 twin's components show the same `demo_posts` rows as F07 from the same seed, on SQLite natively and on MariaDB in the cluster
- [ ] F09 reports exactly the diagnostics F03 emits for the same files, and treats components registered in F07 as supported
- [ ] The demo theme from F10 renders through F05's pipeline, uses the F07 components on its blog and contact pages, and its contact form works through F08
- [ ] The demo theme from F10 is the workload F11 measures, on October RS and on October v4 with the F06 twin
- [ ] The images built in F12 contain the F01 binary configured with `DATABASE_URL` and `APP_KEY`, the F06 twin plugin and the F10 theme, and both editions serve the same seeded posts from MariaDB
- [ ] F11 and F13 deploy, scale and reseed only through the F12 scripts
- [ ] The contact form from F08 works in F13 at 3 pods with requests spread across all pods
