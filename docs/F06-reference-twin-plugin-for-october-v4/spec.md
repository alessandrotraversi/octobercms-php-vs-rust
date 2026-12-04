# Spec: Reference Twin Plugin for October v4

## 1. Technical Overview

`OctoberRs.Demo` is our own October v4 plugin, in `php/plugins/octoberrs/demo/`, that gives October v4
the same `blogPosts`, `blogPost` and `contactForm` components October RS has (F07, F08): same aliases,
properties, page variables, `__SELF__` values, handler name, validation messages and default markup
(ADR 0013). With it, `themes/demo` renders on October v4 unchanged, so pages with components and the
AJAX contact form can be captured as reference fixtures and benchmarked like for like.

It is written from October's public documentation only (ADR 0002): plugin registration, components,
component properties, page variables, AJAX handlers, validation, flash messages, migrations and console
commands. The README records the clean-room review.

The feature also delivers the capture procedure (`october-parity` §2): a script that replays
`request.http` files against a running October v4, writes `expected/`, and strips volatile values; plus
the first reference captures for routing, rendering, components and AJAX.

## 2. Architecture Impact

- New PHP plugin `php/plugins/octoberrs/demo/` (our code; the October install in `php/october/` stays
  git-ignored). Linked into `php/october/plugins/octoberrs/demo` by `scripts/install-v4.sh`.
- `shared/` stays the single source of default markup and seed data. A sync script copies
  `shared/component-markup/*/default.htm` into the plugin's component folders and
  `shared/seed/demo-posts.json` into the plugin; `--check` fails when they differ. The Rust crate keeps
  embedding `shared/` directly (`include_str!`), so it cannot drift.
- `scripts/gates.sh` gains the markup check (runs in CI with the other gates).
- New `scripts/capture-v4.py` and `tests/fixtures/{routing,rendering,components,ajax}/<case>/`.
- New `docs/qa/test-plan.md`: the allowed normalizations (N1…), referenced by fixtures and golden tests.
- No Rust code changes except where captures show October RS differs; those go to the owning feature
  (F04/F05/F07/F08) as fixes, not into F06.

## 3. Technical Decisions

1. **Data lives in October's own database, seeded from the shared seed.** The plugin ships migrations
   for `demo_posts` and `demo_messages` (same columns as F01) and a console command
   `octoberrs:demo-seed` that resets both tables and loads `seed/demo-posts.json` (a synced copy of
   `shared/seed/demo-posts.json`). Natively that is the install's SQLite file; in the cluster it is the
   `october_v4` MariaDB database (ADR 0019). Both editions show the same rows because they load the
   same seed file. Rejected: a second connection to the October RS SQLite file (couples two processes to
   one file and to Laravel Rust's storage format for timestamps).
2. **Component state is exposed the way the shared markup reads it.** The markup reads
   `__SELF__.posts`, `__SELF__.pagination`, `__SELF__.post`; the components set public properties of the
   same names and the same page variables (`posts`, `pagination`, `post`). `{{ __SELF__ }}` prints the
   alias (documented component behavior).
3. **Values are plain arrays with the October RS shapes**: post `{id, title, slug, excerpt, published_at,
   url}` (list) and `{id, title, slug, excerpt, content_html, published_at}` (detail), `published_at` as
   `Y-m-d H:i:s` UTC; `pagination {current, last, per_page, total, previous_url, next_url}`.
4. **URLs** come from the CMS page-URL helper with the page named by `postPage` and the parameter
   named by `pageNumber`'s external reference; page 1 drops the parameter, like October RS.
5. **Not found**: `blogPost` with an empty or unknown slug renders the theme's 404 page with status 404
   through the controller's documented "run the 404 page" call.
6. **Validation**: Laravel validator, rules `required|max:100` (name), `required|max:254|email`
   (email), `required|max:2000` (message), on trimmed values; a failure throws October's validation
   exception so the AJAX framework returns field errors. Success stores one row, sets page variable
   `name` and flashes "Thanks, your message was sent."; a storage failure raises an application error
   "Your message could not be sent. Please try again."
7. **Captures run against `php artisan serve`** (`./scripts/v4.sh start`), never a third-party site.
   `capture-v4.py` uses only the Python standard library, reads `request.http`, stores
   `expected/response.html|json` and `expected/headers.txt` (status line + a fixed allow-list of
   headers), and writes `capture.md` (October, PHP and plugin versions, date, command, stripped values).

### Assumptions (decisions taken without an interview; the user asked to proceed as recommended)

- The PRD's "reads the same SQLite tables" is read as "the same rows from the same seed"
  (Decision 1); `php/README.md` is updated to match.
- Email validation follows Laravel's `email` rule. If captures show it accepts addresses October RS
  rejects (e.g. `a@b`), the difference is recorded in `docs/product/parity/ajax.md` and fixed in F08.
- Captures may also be taken from a copy of the licensed install inside the private workspace
  (PHP 8.3); each `capture.md` names the PHP version used. The install is never committed.
- Quality gates: `./scripts/gates.sh` (auto-detected) plus `php -l` on the plugin and the markup check.

## 4. Component Overview

| Path | Responsibility |
| --- | --- |
| `php/plugins/octoberrs/demo/Plugin.php` | details, component registration, console command |
| `.../components/BlogPosts.php` + `blogposts/default.htm` | list with pagination |
| `.../components/BlogPost.php` + `blogpost/default.htm` | single post, 404 |
| `.../components/ContactForm.php` + `contactform/default.htm` | form and `onSubmit` |
| `.../classes/DemoData.php` | queries and row shaping shared by the components |
| `.../console/DemoSeed.php` | `octoberrs:demo-seed` |
| `.../updates/version.yaml`, `create_demo_tables.php` | migrations |
| `.../seed/demo-posts.json` | synced copy of the shared seed |
| `.../README.md` | install, data, clean-room review |
| `scripts/sync-shared.sh` | copy / `--check` markup and seed |
| `scripts/capture-v4.py` | capture procedure |
| `scripts/install-v4.sh` | links the plugin, migrates, seeds |
| `tests/fixtures/<topic>/<case>/` | reference captures |
| `docs/qa/test-plan.md` | normalizations |

## 5. Interfaces and Error Handling

- Component properties: `blogPosts` — `postsPerPage` (1–50, default 10), `pageNumber` (default 1),
  `sortOrder` (`published_at desc|asc`), `postPage` (default `blog/post`); `blogPost` — `slug`;
  `contactForm` — none. Out-of-range `postsPerPage` raises an application error naming the allowed
  range.
- AJAX: `contactForm::onSubmit` only; any other handler name is October's own "handler not found".
- `octoberrs:demo-seed` prints `seeded 25 demo posts, 0 demo messages`; exits non-zero when the seed
  file is missing or invalid.
- `scripts/sync-shared.sh --check` prints the differing files and exits 1.
- `capture-v4.py <case-dir>…` exits 1 when October v4 is not reachable on `OCTOBER_V4_PORT`.

## 6. Data Model

Same tables as F01, created by the plugin's migration in October's database:
`demo_posts(id, title varchar(200), slug varchar(200) unique, excerpt varchar(500), content_html text,
published_at timestamp, index(published_at, id))`, `demo_messages(id, name varchar(100), email
varchar(254), message varchar(2000), created_at timestamp)`.

## 7. Testing Strategy

- `php -l` on every plugin file; `sync-shared.sh --check`.
- Live checks against October v4 with the plugin: `/blog` titles and order equal October RS's `/blog`;
  `/blog/post/demo-post-01`; unknown slug → 404; contact AJAX valid / invalid.
- Captured fixtures replayed against October RS by the golden tests of F07/F08 (owned there).
