# 0023 — October v4 on Laravel Octane as a second PHP setup in the benchmark

- Status: Accepted
- Date: 2026-12-10
- Deciders: project owner

## Context

The published benchmark (F11, results of 2026-12-06) runs October v4 on php-fpm, which boots the
framework for every request: about 7 ms of CPU per page alone (`php-profile.sh`, 2026-12-05). The
October team pointed out (Sam Georges, email, 2026-12-10) that October v4 also runs on Laravel Octane,
which keeps the application in memory between requests, and that most of the gap likely comes from
that boot. A comparison that leaves out October's fastest supported setup overstates the gap.

## Decision

1. **`PHP_SERVER=fpm|octane`** selects the PHP edition's server, like `FPM_MAX_CHILDREN` selects the
   pool size. `fpm` stays the default, so every earlier command and result is unchanged.
2. **Octane on Swoole.** `php/Dockerfile` gains the `octane` target: the `fpm` image plus the Swoole
   extension (`SWOOLE_VERSION`, pinned) and `laravel/octane` (`OCTANE_VERSION`, pinned), added inside
   the image with `composer require`. `php/october` is not changed. October's private Composer
   repository needs the install's `auth.json`, passed as a BuildKit secret, so it is in no layer.
   `octane.php` is Octane's own published config, unchanged. Swoole because it is the Octane server
   most often used for throughput; FrankenPHP and RoadRunner are left for later.
3. **Same pod shape.** The pod keeps its two containers and its resources: Octane (0.9 CPU, 896 MiB,
   listening on 127.0.0.1:8000) and nginx (`nginx-octane` target, 0.1 CPU) serving the same public
   assets and proxying everything else to Octane over HTTP instead of FastCGI. The seed job keeps the
   fpm image.
4. **Workers.** `OCTANE_WORKERS` (default 2, as for php-fpm) and `OCTANE_MAX_REQUESTS` (default 500,
   Octane's own default; php-fpm never recycles) come from the ConfigMap and are pod annotations, so a
   change restarts the pods. Task workers are off (`--task-workers=0`): no page uses them. The worker
   count is chosen with quick runs, as for php-fpm, and recorded with the results.
5. **OPcache** is turned on for the command line (`opcache.enable_cli`), which Octane uses, so both
   setups run with the same OPcache settings.
6. **Results.** An Octane run writes to `benchmarks/results/<date>-k3d-octane/`, labels the PHP edition
   "October v4 (PHP, Octane)" and records `php_server`, `octane_workers` and `octane_max_requests` in
   `environment.json`. It never replaces the published results page.
7. **Correctness first.** Before measuring, the E2E suite runs with `PHP_SERVER=octane`: a server that
   keeps state between requests must still give every visitor the right page.

## Consequences

- The benchmark can say how October RS compares with October v4's fastest supported setup, which is
  the comparison the October team will judge.
- The Octane image is October's licensed software plus MIT packages: it stays in the local registry,
  like the fpm image (`scripts/k8s/build.sh` refuses any other registry).
- If the gap shrinks, the article and posts that quote the php-fpm figures get an update that says so.
