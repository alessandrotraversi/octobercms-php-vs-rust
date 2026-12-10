#!/usr/bin/env bash
# Benchmark matrix on the local k3d cluster (F11, ADR 0018). `mise run bench` runs it.
#
#   benchmarks/run.sh            full matrix: 2 editions x 1,2,3 pods x 4 pages x c=10,50,100 x 3 runs
#                                (10 s warm-up + 30 s measured per run; about 2.5 hours)
#   benchmarks/run.sh --quick    smoke test: 1 pod, home page, c=10, 1 run, 3 s + 10 s
#                                (results go to a -quick folder and are never published)
#
# Needs: `mise run k8s:up`, then `scripts/k8s/build.sh all` for the current commit (app images and
# the oha load generator). Writes raw JSON per run to benchmarks/results/<date>-k3d[-quick]/ and then
# runs benchmarks/report.py, which writes the summary, the results Markdown and the results page.
source "$(dirname "$0")/../scripts/k8s/lib.sh"

QUICK=false
[ "${1:-}" = "--quick" ] && QUICK=true
EDITIONS=(php rust)
if $QUICK; then
  PODS=(1) PAGES=("/") CONCURRENCY=(10) RUNS=1 WARMUP=3s DURATION=10s
else
  PODS=(1 2 3) PAGES=("/" "/blog" "/blog/post/demo-post-01" "/about") CONCURRENCY=(10 50 100) RUNS=3 WARMUP=10s DURATION=30s
fi
# Narrower runs for checks (results are not the published benchmark), space-separated lists:
#   BENCH_EDITIONS="php" BENCH_PODS="1 2 3" BENCH_PAGES="/" BENCH_CONCURRENCY="50" BENCH_RUNS=1
# shellcheck disable=SC2206  # word splitting is the point
{
  [ -n "${BENCH_EDITIONS:-}" ] && EDITIONS=($BENCH_EDITIONS)
  [ -n "${BENCH_PODS:-}" ] && PODS=($BENCH_PODS)
  [ -n "${BENCH_PAGES:-}" ] && PAGES=($BENCH_PAGES)
  [ -n "${BENCH_CONCURRENCY:-}" ] && CONCURRENCY=($BENCH_CONCURRENCY)
  [ -n "${BENCH_RUNS:-}" ] && RUNS="$BENCH_RUNS"
  :
}
NS_LOAD=octoberbench-load

use_context
TAG="$(image_tag)"
# shellcheck disable=SC2046  # php_images prints two names
for image in $(php_images) october-rs octoberbench-oha; do
  curl -fsS "http://${REGISTRY_PUSH}/v2/${image}/tags/list" | grep -q "\"${TAG}\"" \
    || die "image ${image}:${TAG} is not in the local registry; run: scripts/k8s/build.sh all"
done
kubectl top nodes >/dev/null 2>&1 || die "metrics-server does not answer (kubectl top nodes); wait a minute after k8s:up"

OUT="benchmarks/results/$(date -u +%F)-k3d"
[ "${PHP_SERVER:-fpm}" = octane ] && OUT="${OUT}-octane"
$QUICK && OUT="${OUT}-quick"
# A second run on the same day gets its own folder (-2, -3, ...), never overwriting the first.
if [ -e "$OUT" ]; then n=2; while [ -e "${OUT}-${n}" ]; do n=$((n + 1)); done; OUT="${OUT}-${n}"; fi
mkdir -p "$OUT"
SERVER_NODE="$(kubectl get nodes -l node-role.kubernetes.io/control-plane=true -o jsonpath='{.items[0].metadata.name}')"
STARTED="$(date -u +%FT%TZ)"
say "Benchmark ${STARTED}, tag ${TAG}, results in ${OUT}"

# The environment, recorded once (read by benchmarks/report.py for the results Markdown).
COMMAND="$0 $*"
[ -n "${FPM_MAX_CHILDREN:-}" ] && COMMAND="FPM_MAX_CHILDREN=${FPM_MAX_CHILDREN} ${COMMAND}"
for var in OCTANE_MAX_REQUESTS OCTANE_WORKERS PHP_SERVER; do
  [ -n "${!var:-}" ] && COMMAND="${var}=${!var} ${COMMAND}"
done
for var in BENCH_RUNS BENCH_CONCURRENCY BENCH_PAGES BENCH_PODS BENCH_EDITIONS; do
  [ -n "${!var:-}" ] && COMMAND="${var}=\"${!var}\" ${COMMAND}"
done
"$ROOT/benchmarks/environment.sh" "$TAG" "$COMMAND" >"$OUT/environment.json"

page_id() { case "$1" in /) echo home ;; *) local p="${1#/}"; echo "${p//\//-}" ;; esac; }

# Requests and limits of every app pod of the edition, and the other edition's pod count.
fairness() {   # fairness <ns> <app> <other ns> <other app>
  local pods other
  pods="$(kubectl -n "$1" get pods -l "app=$2" -o json)"
  other="$(kubectl -n "$3" get pods -l "app=$4" --no-headers 2>/dev/null | wc -l | tr -d ' ')"
  PODS_JSON="$pods" python3 -I - "$other" <<'PY'
import json, sys
def cpu(v):  # "1", "900m" -> millicores
    return int(v[:-1]) if v.endswith("m") else int(float(v) * 1000)
def mem(v):  # "1Gi", "896Mi" -> MiB
    units = {"Gi": 1024, "Mi": 1, "Ki": 1 / 1024}
    for u, f in units.items():
        if v.endswith(u):
            return float(v[: -len(u)]) * f
    return float(v) / 1048576
pods = []
import os
for pod in json.loads(os.environ["PODS_JSON"])["items"]:
    if pod["metadata"].get("deletionTimestamp"):   # a pod of the previous rollout, terminating
        continue
    req = {"cpu_m": 0, "mem_mib": 0.0}
    lim = {"cpu_m": 0, "mem_mib": 0.0}
    for c in pod["spec"]["containers"]:
        r, l = c["resources"].get("requests", {}), c["resources"].get("limits", {})
        req["cpu_m"] += cpu(r.get("cpu", "0")); req["mem_mib"] += mem(r.get("memory", "0"))
        lim["cpu_m"] += cpu(l.get("cpu", "0")); lim["mem_mib"] += mem(l.get("memory", "0"))
    # The image each container asked for (spec), with the digest it runs (status.imageID). Not
    # status.image: when two tags hold the same image (a cached build), containerd reports the
    # first tag it pulled, e.g. an older commit's tag for an unchanged october-rs image.
    ids = {s["name"]: s.get("imageID", "") for s in pod.get("status", {}).get("containerStatuses", [])}
    images = {c["image"]: ids.get(c["name"], "") for c in pod["spec"]["containers"]}
    pods.append({"name": pod["metadata"]["name"], "node": pod["spec"].get("nodeName"),
                 "requests": req, "limits": lim, "images": images,
                 "guaranteed": req == lim and req == {"cpu_m": 1000, "mem_mib": 1024.0}})
print(json.dumps({"other_edition_pods": int(sys.argv[1]), "pods": pods}))
PY
}

# CPU time used so far by each running pod of the edition, read from its containers' cgroups
# (usage_usec in cpu.stat): `<pod> <unix time in microseconds> <usage µs summed over containers>`.
# Two snapshots, at the start and the end of the measured window, give each pod's CPU over exactly
# that window; metrics-server averages are too coarse for windows of 10-30 s.
cpu_snapshot() {   # cpu_snapshot <ns> <app>
  local pod containers c usage total t0 t1
  for pod in $(kubectl -n "$1" get pods -l "app=$2" \
      -o jsonpath='{range .items[*]}{.metadata.name}{" "}{.metadata.deletionTimestamp}{"\n"}{end}' | awk 'NF == 1 { print $1 }'); do
  (   # every pod at once, so the snapshots of all pods are taken at nearly the same moment
    containers="$(kubectl -n "$1" get pod "$pod" -o jsonpath='{.spec.containers[*].name}')"
    t0="$(python3 -I -c 'import time; print(time.time_ns() // 1000)')" total=0
    for c in $containers; do
      usage="$(kubectl -n "$1" exec "$pod" -c "$c" -- cat /sys/fs/cgroup/cpu.stat 2>/dev/null | awk '$1 == "usage_usec" { print $2 }')"
      total=$((total + ${usage:-0}))
    done
    t1="$(python3 -I -c 'import time; print(time.time_ns() // 1000)')"
    echo "$pod $(( (t0 + t1) / 2 )) $total"
  ) &
  done
  wait
}

# `kubectl top` every 5 s for the edition's pods (memory; CPU is kept as a cross-check), until the
# sentinel file disappears.
sample() {   # sample <ns> <app> <sentinel> <output>
  while [ -f "$3" ]; do
    kubectl -n "$1" top pods -l "app=$2" --no-headers 2>/dev/null | sed "s/^/$(date +%s) /" >>"$4" || :
    sleep 5
  done
}

total=$(( ${#EDITIONS[@]} * ${#PODS[@]} * ${#PAGES[@]} * ${#CONCURRENCY[@]} * RUNS ))
done_runs=0
for edition in "${EDITIONS[@]}"; do
  if [ "$edition" = php ]; then
    ns="$NS_PHP" app=october-v4 other_ns="$NS_RUST" other=october-rs host=php.octoberbench.localhost
  else
    ns="$NS_RUST" app=october-rs other_ns="$NS_PHP" other=october-v4 host=rust.octoberbench.localhost
  fi
  for pods in "${PODS[@]}"; do
    step "${edition}: ${pods} pod(s)"
    "$ROOT/scripts/k8s/deploy.sh" "$edition" "$pods" >"$OUT/deploy-${edition}-${pods}.log" 2>&1 \
      || { tail -30 "$OUT/deploy-${edition}-${pods}.log" >&2; die "deploy ${edition} ${pods} failed"; }
    fair="$(fairness "$ns" "$app" "$other_ns" "$other")"
    # metrics-server reports new pods after a scrape or two: wait until every pod has a sample.
    for _ in $(seq 1 30); do
      [ "$(kubectl -n "$ns" top pods -l "app=${app}" --no-headers 2>/dev/null | wc -l | tr -d ' ')" -ge "$pods" ] && break
      sleep 5
    done
    for page in "${PAGES[@]}"; do
      for c in "${CONCURRENCY[@]}"; do
        for run in $(seq 1 "$RUNS"); do
          done_runs=$((done_runs + 1))
          name="oha-${edition}-${pods}p-$(page_id "$page")-c${c}-r${run}"
          say "[${done_runs}/${total}] ${name}"
          kubectl -n "$NS_LOAD" delete job "$name" --ignore-not-found --wait=true >/dev/null
          render <deploy/k8s/base/load/oha-job.yaml | sed \
            -e "s#JOB_NAME#${name}#" -e "s#WARMUP#${WARMUP}#g" -e "s#DURATION#${DURATION}#g" \
            -e "s#CONCURRENCY#${c}#g" -e "s#HOST#${host}#g" -e "s#/PAGE_PATH#${page}#g" \
            | kubectl apply -f - >/dev/null
          for _ in $(seq 1 60); do
            kubectl -n "$NS_LOAD" get pods -l "job-name=${name}" --no-headers 2>/dev/null | grep -q . && break
            sleep 1
          done
          kubectl -n "$NS_LOAD" wait --for=condition=ready pod -l "job-name=${name}" --timeout=120s >/dev/null || :
          samples="$(mktemp)" sentinel="$(mktemp)"
          ( sleep "${WARMUP%s}"; sample "$ns" "$app" "$sentinel" "$samples" ) &
          sampler=$!
          # The CPU window starts when the job prints OCTOBERBENCH_MEASURE_START (warm-up done) and
          # ends DURATION later. Timing it from `kubectl wait` instead started it ~2 s late, so the
          # window ran past the load and diluted the CPU (663m measured for a saturated PHP pod).
          ( for _ in $(seq 1 $(( (${WARMUP%s} + 120) * 5 ))); do
              kubectl -n "$NS_LOAD" logs "job/${name}" 2>/dev/null | grep -q '^OCTOBERBENCH_MEASURE_START$' && break
              sleep 0.2
            done
            window_start="$(python3 -I -c 'import time; print(time.time())')"
            cpu_snapshot "$ns" "$app" | sed 's/^/start /'
            sleep "$(python3 -I -c 'import sys, time; print(max(0.0, float(sys.argv[1]) + float(sys.argv[2]) - time.time()))' "$window_start" "${DURATION%s}")"
            cpu_snapshot "$ns" "$app" | sed 's/^/end /' ) >"${samples}.cpu" &
          cpu_window=$!
          wait_s=$(( ${WARMUP%s} + ${DURATION%s} + 120 ))
          status=complete
          kubectl -n "$NS_LOAD" wait --for=condition=complete "job/${name}" --timeout="${wait_s}s" >/dev/null || status=failed
          rm -f "$sentinel"; wait "$sampler" 2>/dev/null || :; wait "$cpu_window" 2>/dev/null || :
          load_node="$(kubectl -n "$NS_LOAD" get pods -l "job-name=${name}" -o jsonpath='{.items[0].spec.nodeName}')"
          kubectl -n "$NS_LOAD" logs "job/${name}" >"${samples}.oha" 2>&1 || :
          EDITION="$edition" PODS="$pods" PAGE="$page" CONC="$c" RUN="$run" STATUS="$status" \
          WARMUP="$WARMUP" DURATION="$DURATION" TAG="$TAG" HOST="$host" LOAD_NODE="$load_node" \
          SERVER_NODE="$SERVER_NODE" FAIR="$fair" \
            python3 -I "$ROOT/benchmarks/collect.py" "${samples}.oha" "$samples" "${samples}.cpu" >"$OUT/${name}.json"
          rm -f "$samples" "${samples}.oha" "${samples}.cpu"
          kubectl -n "$NS_LOAD" delete job "$name" --wait=false >/dev/null
        done
      done
    done
  done
done

step "Report"
# Octane runs (ADR 0023) never replace the published results page.
if $QUICK || [ "${PHP_SERVER:-fpm}" = octane ]; then python3 -I "$ROOT/benchmarks/report.py" "$OUT" --no-site
else python3 -I "$ROOT/benchmarks/report.py" "$OUT"; fi
say "Finished $(date -u +%FT%TZ); started ${STARTED}"
