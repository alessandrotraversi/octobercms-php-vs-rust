#!/usr/bin/env bash
# Runs the F12 contract checks against the local cluster and writes .pids/k8s-verify.txt.
# Expects `mise run k8s:up` and `mise run k8s:build` to have run. Leaves the Rust edition at 1 pod.
source "$(dirname "$0")/lib.sh"
mkdir -p .pids
REPORT=.pids/k8s-verify.txt
exec > >(tee "$REPORT") 2>&1
use_context
fails=0
check() {   # check <id> <description> <command...>
  local id="$1" what="$2"; shift 2
  if "$@"; then say "PASS ${id}: ${what}"; else say "FAIL ${id}: ${what}"; fails=$((fails + 1)); fi
}
spread() {   # three ready pods on three agent nodes, other edition at 0
  local ns="$1" app="$2" other_ns="$3" other="$4" ready nodes others
  ready="$(kubectl -n "$ns" get deploy "$app" -o jsonpath='{.status.readyReplicas}')"
  nodes="$(kubectl -n "$ns" get pods -l "app=$app" -o jsonpath='{range .items[*]}{.spec.nodeName}{"\n"}{end}' | sort -u | wc -l | tr -d ' ')"
  others="$(kubectl -n "$other_ns" get pods -l "app=$other" --no-headers 2>/dev/null | wc -l | tr -d ' ')"
  say "  ${app}: ready=${ready} nodes=${nodes}; ${other} pods=${others}"
  [ "$ready" = 3 ] && [ "$nodes" = 3 ] && [ "$others" = 0 ]
}
home() {   # the demo home page with 200 through the ingress
  local host="$1" body code
  body="$(curl -s -w '\n%{http_code}' --resolve "${host}:80:127.0.0.1" "http://${host}/")"
  code="${body##*$'\n'}"
  say "  GET http://${host}/ -> ${code}"
  [ "$code" = 200 ] && grep -q 'Brook Street Pianos' <<<"$body"
}
timed_deploy() {
  local start=$SECONDS
  "$ROOT/scripts/k8s/deploy.sh" "$1" 3 >".pids/k8s-deploy-$1.log" 2>&1 || { tail -40 ".pids/k8s-deploy-$1.log"; return 1; }
  say "  deploy $1 3 took $((SECONDS - start)) s (includes seeding)"
}

say "F12 verification $(date -u +%FT%TZ), tag $(image_tag)"
docker info --format '  Docker: {{.NCPU}} CPUs, MemTotal {{.MemTotal}}'
check SIZING "Docker VM has at least 8 CPUs and 11 GiB" \
  bash -c '[ "$(docker info --format "{{.NCPU}}")" -ge 8 ] && [ "$(docker info --format "{{.MemTotal}}")" -ge $((11*1024*1024*1024)) ]'
check NODES "1 server and 3 agents labeled octoberbench/role=app" \
  bash -c '[ "$(kubectl get nodes -l octoberbench/role=app --no-headers | wc -l)" -eq 3 ] && [ "$(kubectl get nodes --no-headers | wc -l)" -eq 4 ]'
check VERSIONS "Dockerfile versions match mise.toml" "$ROOT/scripts/k8s/check-versions.sh"
check IMAGES "images for this commit are in the local registry" bash -c "
  for i in october-v4-fpm october-v4-nginx october-rs; do curl -fsS http://${REGISTRY_PUSH}/v2/\$i/tags/list | grep -q '\"$(image_tag)\"' || exit 1; done"
check DEPLOY-PHP "deploy.sh php 3" timed_deploy php
check SPREAD-PHP "3 PHP pods on 3 agent nodes, Rust at 0" spread "$NS_PHP" october-v4 "$NS_RUST" october-rs
check HOME-PHP "php.octoberbench.localhost serves the demo home page" home php.octoberbench.localhost
check DEPLOY-RUST "deploy.sh rust 3" timed_deploy rust
check SPREAD-RUST "3 Rust pods on 3 agent nodes, PHP at 0" spread "$NS_RUST" october-rs "$NS_PHP" october-v4
check HOME-RUST "rust.octoberbench.localhost serves the demo home page" home rust.octoberbench.localhost
check NO-CREDS-CM "no credential values in ConfigMaps" bash -c "
  ! kubectl get cm -A -o yaml | grep -i -E '(password|app_key|database_url)[^:]*:[[:space:]]*[^[:space:]]'"
check NO-CREDS-GIT "deploy/ mentions secrets only by name" bash -c "
  ! git grep -i -n -E 'password|secret' -- deploy/ | grep -v -E 'secretKeyRef|secretRef|name: (mariadb|october-v4|october-rs)$|key: (root-password|password)|MARIADB_(ROOT_)?PASSWORD|_PASSWORD$|Secret|#'"
posts() { kubectl -n "$NS_DB" exec mariadb-0 -- sh -c 'mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" -N -e "SELECT COUNT(*) FROM october_rs.demo_posts"' 2>/dev/null; }
persist() {
  local before after
  before="$(posts)"
  kubectl -n "$NS_DB" delete pod mariadb-0 --wait=true >/dev/null
  kubectl -n "$NS_DB" rollout status statefulset/mariadb --timeout="$ROLLOUT_TIMEOUT" >/dev/null
  kubectl -n "$NS_DB" wait --for=condition=ready pod/mariadb-0 --timeout="$ROLLOUT_TIMEOUT" >/dev/null
  after="$(posts)"
  say "  demo_posts before ${before:-?}, after ${after:-?}"
  [ -n "$before" ] && [ "$before" = "$after" ] && [ "$before" -eq 25 ]
}
check PERSIST "deleting the MariaDB pod keeps the seeded data" persist
check DOWN-ASKS "cluster.sh down deletes nothing without confirmation" bash -c "
  '$ROOT/scripts/k8s/cluster.sh' down </dev/null; k3d cluster list | grep -q '^${CLUSTER} '"
"$ROOT/scripts/k8s/deploy.sh" rust 1 >/dev/null 2>&1 || :
say "${fails} failed"
exit $((fails > 0))
