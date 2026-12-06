# Spec: Benchmark and Results Page

## 1. Technical Overview

`benchmarks/run.sh` (`mise run bench`) drives the F12 cluster through the ADR 0018 matrix and
`benchmarks/report.py` turns the raw run records into a summary, a results Markdown and a static
results page. Nothing on the page or in the Markdown is typed by hand.

## 2. Scope

**Included:** load-generator image and Job, Traefik on the server node, the runner, per-run records
with fairness checks and resource samples, the report (summary, Markdown, page), the `--check` mode,
the reproducibility comparison, `benchmarks/README.md`.
**Deferred:** publishing the page outside the repository (repository stays private).

## 3. Technical Decisions

1. **Load generator:** `oha` 1.17.0 built with `cargo install --locked` into `octoberbench-oha`
   (`benchmarks/oha.Dockerfile`, same pinned Rust and runtime images), pushed by
   `scripts/k8s/build.sh load|all` to the local registry. One Job per run
   (`deploy/k8s/base/load/oha-job.yaml`) on the server node, 2 CPU / 256 MiB guaranteed:
   `oha -z 10s` warm-up (output discarded), then `oha -z 30s --output-format json`, both with
   `-w` (in-flight requests at the deadline are awaited, not counted as errors) and `--host`
   set to the edition's ingress host, against `traefik.kube-system.svc.cluster.local`.
2. **Traefik on the server node** through a k3s `HelmChartConfig` applied by `cluster.sh up`, which
   waits until every Traefik pod is ready there (ADR 0018: app nodes run only the edition).
3. **Matrix** 2 × 3 × 4 × 3 × 3 = 216 runs; `--quick` runs 1 pod, `/`, c=10, 1 run, 3 s + 10 s into a
   `-quick` folder that is never published. A second run on the same day gets `-2`, `-3`.
4. **Per-run record:** oha's JSON unchanged, run parameters, job status, load node and server node,
   fairness (other edition's pod count; each app pod's summed requests and limits) and `kubectl top`
   samples every 5 s during the measured window.
5. **Validity:** error rate = (transport errors + non-2xx) ÷ all requests; a run is invalid above
   0.1%, or when the job failed, the other edition had pods, a pod was not 1000m / 1024 MiB with
   requests = limits, the pod count was wrong, or oha ran off the server node.
6. **Summary per cell:** medians of valid runs for req/s, p50 and p99 (ms); CPU (mean per pod,
   median across runs) and memory (max per pod); scaling efficiency against the 1-pod cell.
7. **Page:** static HTML with inline SVG bars (req/s and p99 at concurrency 50) and a full table per
   page; system fonts, no scripts, no external requests; labeled "Local k3d cluster on a Mac mini".
8. **No hand-typed figures:** `report.py --check` regenerates the summary, Markdown and page in
   memory and fails if any committed file differs. Output is deterministic (no generation time).
9. **Reproducibility:** `benchmarks/compare.py` compares two runs cell by cell: each median req/s must repeat
   within 10%; p50 and p99 changes beyond 10% are listed, not judged. `report.py <dir> --repeat <other>`
   adds a `Repeat run` section to the Markdown (every median in both runs, with the change) and the repeat
   run's p99 to the page. Amended 2026-12-06: the first two full runs repeated every req/s median within
   10% but 37 of 144 latency medians did not (saturated pods queue; the wait varies between runs).

### Assumptions
- metrics-server (bundled with k3s) answers `kubectl top` a minute after the cluster starts.
- The PHP pod's requests/limits are summed over php-fpm and nginx (900m + 100m, 896 + 128 MiB).

## 4. Component Overview

| Path | Responsibility |
| --- | --- |
| `benchmarks/oha.Dockerfile` | load-generator image |
| `deploy/k8s/base/load/oha-job.yaml` | one run |
| `deploy/k8s/base/traefik-config.yaml` | Traefik placement |
| `benchmarks/run.sh` | matrix, fairness, sampling |
| `benchmarks/environment.sh` | environment record |
| `benchmarks/collect.py` | per-run record |
| `benchmarks/report.py` | summary, Markdown, page, `--check` |
| `benchmarks/compare.py` | reproducibility |
| `benchmarks/README.md` | how to run it |

## 5. Error Handling

Missing images for the commit, unreachable metrics-server, or a failed deploy stop the run with a
message; a failed or slow Job is recorded as an invalid run and the matrix continues.

## 6. Data Model

None (JSON files under `benchmarks/results/`).

## 7. Testing Strategy

Offline: shellcheck; kubeconform on the Job; `report.py` on synthetic records in a temporary folder
(216 runs, one with errors above 0.1%, `--check` passes then fails after an edit; page screenshots
at 1100 and 390 px); `compare.py` on identical runs. On the cluster: `run.sh --quick`, then the full
matrix twice.
