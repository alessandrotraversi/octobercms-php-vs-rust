# OctoberRs.Demo — October v4 twin plugin

Our own October v4 plugin providing `blogPosts`, `blogPost` and `contactForm` with the same
properties, page variables, handler name, validation messages and default markup as October RS
(ADR 0013, PRD F06, `docs/F06-reference-twin-plugin-for-october-v4/`). It exists so that `themes/demo`
runs unchanged on October v4 for fixture captures and the benchmark. Never published to the
Marketplace.

## Layout

| Path | What |
| --- | --- |
| `Plugin.php` | details, components, the `octoberrs:demo-seed` command |
| `components/` | the three components; `*/default.htm` are copies of `shared/component-markup/` |
| `classes/DemoData.php` | queries on `demo_posts` and `demo_messages` |
| `console/DemoSeed.php` | resets both tables and loads `seed/demo-posts.json` |
| `seed/demo-posts.json` | copy of `shared/seed/demo-posts.json` |
| `updates/` | migration creating the two tables (same columns as October RS, F01) |

The copies are made by `./scripts/sync-shared.sh`; `./scripts/gates.sh` fails when they differ.
Edit `shared/`, never the copies.

## Install

`./scripts/install-v4.sh` links this folder to `php/october/plugins/octoberrs/demo`, runs
`october:migrate` (creates the tables) and `octoberrs:demo-seed`. By hand, from `php/october/`:

```bash
mkdir -p plugins/octoberrs && ln -s ../../../plugins/octoberrs/demo plugins/octoberrs/demo
mise exec -- php artisan october:migrate
mise exec -- php artisan octoberrs:demo-seed     # seeded 25 demo posts, 0 demo messages
```

Data lives in October's own database (SQLite natively, the `october_v4` MariaDB database in the
cluster). Both editions show the same rows because both load the same seed file.

## Clean-room review

Written from October's public documentation only; no October CMS source code was copied, read for
reference or translated (ADR 0002). Pages used:

- Building CMS Components — https://docs.octobercms.com/4.x/extend/cms-components.html
  (registration, `defineProperties`, `onRun`, `$this->page[...]`, `property`, `paramName`,
  `components/<class lowercase>/default.htm`, `setStatusCode(404)` + `controller->run('404')`,
  component AJAX handlers, `__SELF__`)
- Components — https://docs.octobercms.com/4.x/cms/themes/components.html
- Validation — https://docs.octobercms.com/4.x/cms/features/validation.html (`ValidationException`)
- AJAX Event Handlers — https://docs.octobercms.com/4.x/ajax/handlers.html; `Flash::success`
- Plugin version file and migrations — https://docs.octobercms.com/3.x/extend/system/plugins.html
- Console commands (`registerConsoleCommand`) — https://docs.octobercms.com/2.x/console/development.html
- Laravel 12 documentation for the query builder, schema builder, validator and console commands.

Two calls are used from general October knowledge rather than a page quoted above:
`$this->controller->pageUrl($name, $params, $routePersistence)` and
`$this->controller->getPage()->getBaseFileName()`. The captures in `tests/fixtures/` check their
results.

Reviewed 2026-12-04 by Claude (October RS project agent); to be confirmed by the project owner.
