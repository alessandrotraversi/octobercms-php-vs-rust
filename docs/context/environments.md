# Environments

> The Cargo workspace (`rust/`) does not exist yet. Commands below are the target; update this file in the
> same commit that changes them.

## Local (October RS)

| Action | Command |
| --- | --- |
| Start | `./scripts/init.sh` — builds `october-rs-cli` and runs `serve` in the background |
| Stop | `./scripts/stop.sh` |
| Reset | `./scripts/stop.sh --clean` — also deletes `storage/october-rs.sqlite` and `.pids/` |
| Logs | `.pids/backend.log` |
| Health | `GET http://127.0.0.1:${OCTOBER_RS_PORT:-8080}/` returns the demo theme home page |

- Port: `OCTOBER_RS_PORT` (default 8080). Theme: `OCTOBER_RS_THEME` (default `themes/demo`).
- Database: `OCTOBER_RS_DATABASE` (default `storage/october-rs.sqlite`), migrated and seeded on start.

## Fixtures and sample data

- Reference captures: `tests/fixtures/<topic>/<case>/` (see `october-parity` skill).
- compat:check corpus: `tests/fixtures/compat/<case>/`.
- Demo content: seeded blog posts for the post list component (seed lives with the migrations).

## October v4 (reference, local)

- Installed in `php/october/` inside this repository and git-ignored (ADR 0016); `OCTOBER_V4_PATH` in `.env`
  holds its absolute path. Install steps: `php/README.md` (PHP and Composer from mise; on macOS the PHP build needs the Homebrew build dependencies listed there first).
- `./scripts/v4.sh start|stop|status` serves it with `php artisan serve` on `OCTOBER_V4_PORT` (default 8081),
  for captures only; the benchmark uses nginx + PHP-FPM (ADR 0014).
- Used only to capture fixtures and for the benchmark; same rows as October RS, loaded from `shared/seed/demo-posts.json`
  by the twin plugin's `php artisan octoberrs:demo-seed` (F06).
- Side-by-side check: `mise exec -- python3 scripts/check-v4.py`; captures: `mise exec -- python3 scripts/capture-v4.py --all`
  (normalizations in `docs/qa/test-plan.md`).

## Local services (Docker Compose) — ADR 0022

| Action | Command |
| --- | --- |
| Start | `mise run services:up` (`docker compose up -d --wait`) |
| Stop | `mise run services:down` (data kept in the `october-rs_mariadb-data` volume) |
| Reset data | `docker compose down -v` |

MariaDB 11.8 on `127.0.0.1:3306`, databases `october_rs`, `october_v4`, `october_rs_test`, user
`october`. Passwords and `TEST_MARIADB_URL` live in `.env`. Tests that need MariaDB are skipped when
`TEST_MARIADB_URL` is unset.

## Local Kubernetes (E2E and benchmark) — ADR 0018

| Item | Value |
| --- | --- |
| Cluster | k3d `octoberbench`: 1 server + 3 agents (`octoberbench/role=app`) |
| Registry | `k3d-octoberbench-registry:5050` (push from the host to `localhost:5050`) |
| Ingress | Traefik from k3s; hosts `php.octoberbench.localhost`, `rust.octoberbench.localhost` (port 80) |
| Namespaces | `octoberbench-php`, `octoberbench-rust`, `octoberbench-db`, `octoberbench-load` |
| Database | MariaDB StatefulSet, databases `october_v4` and `october_rs` (ADR 0019) |
| Pod budget | 1 CPU / 1 GiB per app pod, requests = limits; 1, 2 or 3 replicas; no HPA |
| Docker VM | Docker Desktop (built-in Kubernetes off): 12 CPUs, 12 GB memory (Settings → Resources); minimum 8 CPUs / 12 GB |
| Tools | k3d, kubectl, helm from `mise.toml` |

| Action | Command |
| --- | --- |
| Pin base images (once, then commit `deploy/images.env`) | `scripts/k8s/pin-images.sh` |
| Create cluster | `mise run k8s:up` |
| Build images | `mise run k8s:build` |
| Deploy | `mise run k8s:deploy rust 3` (other edition goes to 0) |
| Reseed | `mise run k8s:seed` |
| Verify F12 (writes `.pids/k8s-verify.txt`) | `scripts/k8s/verify.sh` |
| E2E | `mise run e2e` |
| Benchmark | `mise run bench` |
| Delete | `mise run k8s:down` (asks first) |

Secrets (`MARIADB_*`, one `APP_KEY` per edition) are generated with `openssl rand` inside the scripts
and created directly as Kubernetes Secrets; they are never written to files or printed.

## Benchmark machine

The project owner's Mac mini (Apple silicon, macOS): 12 cores, 24 GB memory, running the k3d cluster above
(ADR 0018). Measured 2026-12-03: Docker Desktop had 12 CPUs and 7.7 GB; memory raised to 12 GB, which `docker info`
reports as 12 CPUs and 12,526,043,136 bytes (11.7 GiB). The sizing check uses `MemTotal ≥ 11 GiB`.
Recorded in every `benchmarks/results/<date>-<machine>.md`: CPU, cores, RAM, OS, Rust, PHP, October
and October RS versions, `oha` version and the exact commands.
