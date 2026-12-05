# 0018 — Benchmark and E2E tests on a local k3d cluster with 1, 2 and 3 pods

- Status: Accepted
- Date: 2026-12-03
- Supersedes: 0014 (benchmark natively on macOS)
- Deciders: project owner, architect, qa-engineer

## Context

The project owner wants the comparison between the PHP edition (October v4) and the Rust edition
(October RS) to run on Kubernetes, locally, with 1, 2 and 3 pods per edition, and the end-to-end tests
to run there too. The cluster setup follows the project owner's existing pattern in
`alessandrotraversi/devops-app-api` (agent `ambiente-local-prod`): k3d (k3s in Docker), a k3d local
registry on port 5050, Traefik as the ingress controller shipped with k3s, metrics-server and
local-path storage from k3s, Kustomize base + overlays, images tagged with the short commit hash
(never `latest`), secrets generated with `openssl rand` and created directly in the cluster.

The development loop (FDD implement → evaluate → fix) stays native (`scripts/init.sh`): rebuilding
images on every evaluation cycle would make each cycle several times slower.

## Decision

### Cluster

```
k3d registry create octoberbench-registry --port 5050
k3d cluster create octoberbench --servers 1 --agents 3 \
  --registry-use k3d-octoberbench-registry:5050 -p "80:80@loadbalancer"
```

- Agents are labeled `octoberbench/role=app`; app pods run only there, spread one per node with
  `topologySpreadConstraints` (so 3 replicas land on 3 nodes).
- The server node runs MariaDB, Traefik, metrics-server and the load generator (node affinity), so the
  generator does not share a node with the pods it measures.
- k3d, kubectl and helm versions are pinned in `mise.toml` (ADR 0017). The Docker engine is **Docker Desktop**
  (decided 2026-12-03); its built-in Kubernetes stays off, k3d runs on its engine. The Docker VM needs at least 8 CPUs and 12 GB of memory; `scripts/k8s/cluster.sh` checks
  and refuses to start below that.

### Workloads (namespaces `octoberbench-php`, `octoberbench-rust`, `octoberbench-db`, `octoberbench-load`)

| Edition | Pod | Resources per pod (requests = limits, QoS Guaranteed) |
| --- | --- | --- |
| PHP (October v4) | `php-fpm` container (PHP version = `mise.toml` pin, OPcache on, debug off) + `nginx` sidecar speaking FastCGI | 1 CPU and 1 GiB in total: php-fpm 900m / 896Mi (static pool of 2 workers, `FPM_MAX_CHILDREN`; see `benchmarks/README.md`), nginx 100m / 128Mi |
| Rust (October RS) | `october-rs` container, release build | 1 CPU and 1 GiB |

- Both editions sit behind the same Traefik ingress: `php.octoberbench.localhost`,
  `rust.octoberbench.localhost`. Fixed replica counts (1, 2, 3) set by the scripts; **no HPA** during
  tests, so the experiment controls the pod count.
- **Only one edition runs at a time** during a benchmark: the other is scaled to 0, so they never
  compete for the same CPUs.
- Probes: readiness on `/` (theme home page), liveness on a lightweight path, startup probe for PHP.
- `securityContext` non-root, no privilege escalation, `capabilities.drop: [ALL]`, `seccompProfile:
  RuntimeDefault`, `automountServiceAccountToken: false`.

### Images

- `php/Dockerfile`: PHP-FPM image whose PHP version matches `mise.toml`; copies `php/october/`
  (October's licensed code), the twin plugin and `themes/demo`. **This image contains October CMS and is
  pushed only to the local k3d registry; never to any other registry, never published** (ADR 0002).
- `rust/Dockerfile`: multi-stage build with the Rust version from `mise.toml`, runtime on a minimal
  Debian image, `themes/demo` copied in.
- `scripts/k8s/check-versions.sh` fails if a Dockerfile's language version differs from `mise.toml`.
- Tags: `$(git rev-parse --short HEAD)` plus `-dirty` when the tree has changes.

### Tests in the cluster

- **E2E suite** (`tests/e2e/`): HTTP checks and Playwright against each edition at 1, 2 and 3 replicas:
  every demo page, the AJAX contact form (CSRF and session must work across replicas, ADR 0020),
  the 404 page, and the same golden normalizations as the native tests.
- **Benchmark** (`benchmarks/`): `oha` running as a Kubernetes Job on the server node, hitting the
  ingress host of the active edition.
  - Matrix: 2 editions × 3 replica counts × 4 pages (`/`, `/blog`, `/blog/post/<fixed slug>`,
    `/about`) × concurrency 10, 50 and 100 × 3 runs.
  - Each run: 10 s warm-up, 30 s measured. The full matrix takes about 2.5 hours.
  - Reported per cell: median requests per second, p50 and p99 latency, error rate, and CPU and memory
    per pod (sampled from metrics-server every 5 s).
  - Derived: scaling efficiency = RPS(n pods) / (n × RPS(1 pod)).
  - Runs with more than 0.1% errors are invalid.
- Data reset before each edition: the seed job recreates the demo tables from the same SQL file.

### Publication

Same rules as before: raw JSON, cluster and machine record (Mac mini model, CPU, memory, Docker engine
and VM size, k3d/k3s/Traefik/MariaDB versions, both image tags), exact commands, results page generated
from the JSON. Results are labeled "local k3d cluster on a Mac mini". Laravel's 18x is never presented
as ours, and the October team reviews the setup before any public use.

## Alternatives

- Native macOS benchmark (ADR 0014): less overhead, but no horizontal scaling story and not what
  production deployments look like.
- kind or Docker Desktop Kubernetes: workable; k3d matches the project owner's existing setup.
- HPA-driven scaling: measures the autoscaler, not the editions.

## Consequences

- Both editions pay the same virtualization and ingress cost, so the comparison stays fair; absolute
  numbers will be lower than on bare metal.
- Sessions and CSRF must be shared across replicas (ADR 0020), and the cluster needs MariaDB
  (ADR 0019).
- New work: F12 (local Kubernetes environment) and F13 (E2E suite in Kubernetes) in the PRD.
- Ownership: a `platform-engineer` agent (staged in `docs/adr/skill-updates/`) builds and runs the cluster.

## Deferred

Prometheus/Grafana dashboards (metrics-server is enough for the PoC), NetworkPolicies and TLS on the
ingress (not needed to compare runtimes), autoscaling experiments.

## Amendments

- 2026-12-04 (F11): Traefik is placed on the server node with a k3s `HelmChartConfig`
  (`deploy/k8s/base/traefik-config.yaml`); the load generator is `oha` 1.17.0 in the local image
  `octoberbench-oha`, one Job per run with `-w` and the edition's `--host`.
