# Benchmark: October v4 and October RS on a local k3d cluster

F11 (ADR 0018). Both editions serve the same theme (`themes/demo`) with the same data. One edition
runs at a time with 1, 2 or 3 pods of 1 CPU and 1 GiB each; `oha` sends the load from the cluster's
server node through the same Traefik ingress. Results are labeled "local k3d cluster on a Mac mini".
Laravel's own "18x" figure is Laravel's and is never presented as ours.

## Before the first run

1. Docker Desktop with at least 8 CPUs and 12 GB (Settings → Resources); the reference machine uses 12 CPUs.
2. `mise install` (tools from `mise.toml`).
3. October v4 installed in `php/october/` (`php/README.md`, F06).
4. `scripts/k8s/pin-images.sh` once if `deploy/images.env` has no digests.

## Run

```bash
mise run k8s:up                 # cluster, registry, MariaDB, Secrets (idempotent)
scripts/k8s/build.sh all        # app images and the oha image, tagged with the current commit
benchmarks/run.sh --quick       # 2-minute smoke test; results in benchmarks/results/<date>-k3d-quick/
mise run bench                  # full matrix, about 2.5 hours
```

Commit first: images are tagged with the commit (`-dirty` when the tree has changes), and the
results record that tag. Keep the Mac awake and avoid other heavy work during the run.

## What one run does

For each edition (PHP, then Rust) and each pod count (1, 2, 3): `scripts/k8s/deploy.sh` scales the
other edition to 0, reseeds the data and rolls out the pods; then for each page (`/`, `/blog`,
`/blog/post/demo-post-01`, `/about`), concurrency (10, 50, 100) and repetition (3) a Job runs
`oha -z 10s` (warm-up, discarded) and `oha -z 30s` (measured, JSON). `kubectl top` samples the
edition's pods every 5 s during the measured window.

Each run's record (`benchmarks/results/<date>-k3d/oha-<edition>-<n>p-<page>-c<c>-r<run>.json`) keeps
oha's JSON, the samples and the checks: the other edition's pod count, each app pod's requests and
limits, and the load generator's node.

## Outputs

- `benchmarks/results/<date>-k3d/summary.json`: medians per cell (req/s, p50, p99, CPU and memory
  per pod) and scaling efficiency = req/s(n pods) ÷ (n × req/s(1 pod)).
- `benchmarks/results/<date>-k3d.md`: machine, Docker VM, nodes and versions, image tags and
  digests, `mise.toml` versions, the commands, and every cell.
- `benchmarks/site/index.html`: the results page, generated from the records.

A run is **invalid** and left out of every median when more than 0.1% of its requests fail (transport
errors or non-2xx), its job fails, the other edition has pods, an app pod is not 1 CPU / 1 GiB with
requests = limits, or the load generator is not on the server node. Invalid runs are listed in the
Markdown.

## Checks

```bash
python3 -I benchmarks/report.py benchmarks/results/<date>-k3d --check   # page and Markdown match the records
python3 -I benchmarks/compare.py benchmarks/results/<a>-k3d benchmarks/results/<b>-k3d   # req/s within 10%
python3 -I benchmarks/report.py benchmarks/results/<b>-k3d --repeat benchmarks/results/<a>-k3d   # page and Markdown with both runs
```

## When an edition looks slow

`scripts/k8s/php-profile.sh [requests]` sends requests one at a time from inside a running October v4 pod
(no load generator, no queueing). It reports the wall time and the php-fpm CPU time per request,
MariaDB statements and connections per request, DNS and TCP connect time to MariaDB, the sessions
table size and whether the cache folders are writable, with and without a session cookie (`oha`
sends none). Output in `.pids/php-profile.txt`. Read it before a full run: a wall time far above the
CPU time means the request is waiting on something, not computing.

The php-fpm worker count is `FPM_MAX_CHILDREN` (default 2), read by `scripts/k8s/deploy.sh` and
recorded in each run's environment as `php_fpm_max_children`. To compare counts, rebuild once
(`scripts/k8s/build.sh php`) and run, for example, `FPM_MAX_CHILDREN=4 benchmarks/run.sh --quick`.

Why 2: October v4 is CPU-bound in this setup (about 7 ms of CPU per page alone, no waiting on
MariaDB, `php-profile.sh` of 2026-12-05). Each pod has 0.9 CPU for php-fpm; with 8 workers the CPU
goes into contention and throttling. Quick runs on `/` at concurrency 10, 1 pod: 2 workers 137.6
req/s (p99 94 ms), 4 workers 119.8 req/s, 8 workers 73.1 req/s. Two workers per CPU is the
common sizing for CPU-bound PHP and the fairest setting found for October v4.

## October v4 on Laravel Octane

`PHP_SERVER=octane` runs the PHP edition on Laravel Octane (Swoole) instead of php-fpm (ADR 0023):
October stays in memory between requests instead of booting for each one. Same pods, resources, data
and pages; only the PHP server changes.

```bash
scripts/k8s/build.sh php                               # also builds october-v4-octane and its nginx
PHP_SERVER=octane mise run e2e                         # correctness first: every check must pass
for w in 1 2 4; do PHP_SERVER=octane OCTANE_WORKERS=$w benchmarks/run.sh --quick; done
PHP_SERVER=octane OCTANE_WORKERS=<best> mise run bench # full matrix; results in <date>-k3d-octane/
```

`OCTANE_WORKERS` defaults to 2 and `OCTANE_MAX_REQUESTS` to 500 (Octane's default). Both are recorded
in `environment.json`. An Octane run never replaces the published results page.

## Sessions

Both editions keep the session in an encrypted cookie (ADR 0020, amended 2026-12-05). With database
sessions October v4 inserted a session row on every page view and slowed down as the table grew
(runs `2026-12-05-k3d-3` and `-4`, not published). For a narrower check than the full benchmark,
`benchmarks/run.sh` reads `BENCH_EDITIONS`, `BENCH_PODS`, `BENCH_PAGES`, `BENCH_CONCURRENCY` and
`BENCH_RUNS` (space-separated lists), and records them in the command.
