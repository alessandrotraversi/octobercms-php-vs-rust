#!/usr/bin/env bash
# F13: E2E suite on the local k3d cluster (`mise run e2e`). Both editions at 1, 2 and 3 pods, reseeded
# before each combination; HTTP and browser checks from tests/e2e/suite.py; per-pod request counts
# from the pod logs (Kubernetes probes left out); report in tests/e2e/reports/<date>/report.md and report.json.
# Needs: `mise run k8s:up`, `scripts/k8s/build.sh all` for the current commit, Google Chrome.
source "$(dirname "$0")/../../scripts/k8s/lib.sh"
use_context

VENV="$ROOT/.venv-e2e"
if [ ! -x "$VENV/bin/python" ]; then
  step "Python environment for the suite (.venv-e2e)"
  mise exec -- python -m venv "$VENV"
  "$VENV/bin/pip" install --quiet -r "$ROOT/tests/e2e/requirements.txt"
fi

# Google Chrome if installed, otherwise Playwright's own Chromium (downloaded once, about 150 MB).
if [ -d "/Applications/Google Chrome.app" ]; then
  export E2E_CHROME_CHANNEL=chrome
else
  export E2E_CHROME_CHANNEL=""
  step "No Google Chrome in /Applications: installing Playwright's Chromium (once)"
  "$VENV/bin/python" -m playwright install chromium
fi

OUT="tests/e2e/reports/$(date -u +%F)"
if [ -e "$OUT" ]; then n=2; while [ -e "${OUT}-${n}" ]; do n=$((n + 1)); done; OUT="${OUT}-${n}"; fi
mkdir -p "$OUT"
started=$SECONDS

for edition in php rust; do
  for pods in 1 2 3; do
    step "${edition} at ${pods} pod(s)"
    "$ROOT/scripts/k8s/deploy.sh" "$edition" "$pods" >"$OUT/deploy-${edition}-${pods}.log" 2>&1 \
      || { tail -30 "$OUT/deploy-${edition}-${pods}.log" >&2; die "deploy ${edition} ${pods} failed"; }
    if [ "$edition" = php ]; then ns="$NS_PHP" app=october-v4 container=nginx pattern='"(GET|POST) '
    else ns="$NS_RUST" app=october-rs container=october-rs pattern='october_rs::access'; fi
    since="$(date -u +%FT%TZ)"
    sleep 1
    "$VENV/bin/python" "$ROOT/tests/e2e/suite.py" --edition "$edition" --pods "$pods" --out "$OUT" || :
    # Requests each pod served during the suite (nginx access lines / October RS access events).
    {
      printf '{'
      first=true
      for pod in $(kubectl -n "$ns" get pods -l "app=${app}" -o jsonpath='{.items[*].metadata.name}'); do
        count="$(kubectl -n "$ns" logs "$pod" -c "$container" --since-time="$since" | grep -v 'kube-probe/' | grep -c -E "$pattern" || :)"
        $first || printf ','
        printf '"%s":%s' "$pod" "${count:-0}"
        first=false
      done
      printf '}\n'
    } >"$OUT/${edition}-${pods}-pods.json"
  done
done

say "suite finished in $((SECONDS - started)) s"
"$VENV/bin/python" "$ROOT/tests/e2e/report.py" "$OUT"
