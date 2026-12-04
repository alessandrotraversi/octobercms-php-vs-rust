#!/usr/bin/env bash
# Migrates and seeds the demo data for one or both editions (F12, ADR 0019): a Job per edition runs
# the edition's own migrations and the shared seed (25 posts, empty messages).
#   scripts/k8s/seed.sh php|rust|all
source "$(dirname "$0")/lib.sh"

what="${1:-all}"
case "$what" in php|rust|all) ;; *) die "usage: $0 php|rust|all" ;; esac
use_context
TAG="$(image_tag)"

run_job() {   # run_job <namespace> <job manifest> <job name>
  local ns="$1" file="$2" job="$3"
  step "Seeding ${ns} (image tag ${TAG})"
  kubectl -n "$ns" delete job "$job" --ignore-not-found --wait=true >/dev/null
  render <"$file" | kubectl apply -f -
  if ! kubectl -n "$ns" wait --for=condition=complete "job/$job" --timeout="$ROLLOUT_TIMEOUT"; then
    kubectl -n "$ns" logs "job/$job" --tail=50 >&2 || :
    die "seed job ${ns}/${job} did not complete"
  fi
  kubectl -n "$ns" logs "job/$job" --tail=5
}

if [ "$what" = php ] || [ "$what" = all ]; then
  run_job "$NS_PHP" deploy/k8s/base/php/seed-job.yaml october-v4-seed
fi
if [ "$what" = rust ] || [ "$what" = all ]; then
  run_job "$NS_RUST" deploy/k8s/base/rust/seed-job.yaml october-rs-seed
fi
