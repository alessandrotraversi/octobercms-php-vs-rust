#!/usr/bin/env bash
# Deploys one edition with a fixed pod count and scales the other to 0 (F12, ADR 0018).
#   scripts/k8s/deploy.sh php|rust 0|1|2|3
# Uses the images built for the current commit (IMAGE_TAG overrides). Seeds the edition's data,
# waits up to 180 s for the rollout, then checks the ingress host.
source "$(dirname "$0")/lib.sh"

edition="${1:-}" replicas="${2:-}"
[[ "${FPM_MAX_CHILDREN:-2}" =~ ^[1-9][0-9]?$ ]] || die "FPM_MAX_CHILDREN must be a number from 1 to 99"
case "${PHP_SERVER:-fpm}" in fpm|octane) ;; *) die "PHP_SERVER must be fpm or octane (ADR 0023)" ;; esac
[[ "${OCTANE_WORKERS:-2}" =~ ^[1-9][0-9]?$ ]] || die "OCTANE_WORKERS must be a number from 1 to 99"
[[ "${OCTANE_MAX_REQUESTS:-500}" =~ ^[1-9][0-9]{0,6}$ ]] || die "OCTANE_MAX_REQUESTS must be a number from 1 to 9999999"
case "$edition" in php|rust) ;; *) die "usage: $0 php|rust 0|1|2|3" ;; esac
case "$replicas" in 0|1|2|3) ;; *) die "usage: $0 php|rust 0|1|2|3" ;; esac
use_context
TAG="$(image_tag)"

if [ "$edition" = php ]; then
  ns="$NS_PHP" deploy=october-v4 other_ns="$NS_RUST" other=october-rs host=php.octoberbench.localhost
  read -r -a images <<<"$(php_images)"
  say "PHP server: ${PHP_SERVER:-fpm}"
else
  ns="$NS_RUST" deploy=october-rs other_ns="$NS_PHP" other=october-v4 host=rust.octoberbench.localhost
  images=(october-rs)
fi
for image in "${images[@]}"; do
  curl -fsS "http://${REGISTRY_PUSH}/v2/${image}/tags/list" | grep -q "\"${TAG}\"" \
    || die "image ${image}:${TAG} is not in the local registry; run: scripts/k8s/build.sh ${edition}"
done

step "Scaling ${other_ns}/${other} to 0"
if kubectl -n "$other_ns" get deploy "$other" >/dev/null 2>&1; then
  kubectl -n "$other_ns" scale deploy "$other" --replicas=0
  kubectl -n "$other_ns" wait --for=delete pod -l "app=${other}" --timeout="$ROLLOUT_TIMEOUT" || :
else
  say "not deployed"
fi

step "Applying ${edition} (tag ${TAG})"
current="$(kubectl -n "$ns" get deploy "$deploy" -o jsonpath='{.spec.replicas}' 2>/dev/null || echo 0)"
kubectl kustomize "deploy/k8s/overlays/${edition}" | render \
  | sed -e "s/^  replicas: 0$/  replicas: ${current:-0}/" | kubectl apply -f -

if [ "$replicas" -gt 0 ]; then
  "$ROOT/scripts/k8s/seed.sh" "$edition"
fi

step "Scaling ${ns}/${deploy} to ${replicas}"
kubectl -n "$ns" scale deploy "$deploy" --replicas="$replicas"
kubectl -n "$ns" rollout status "deploy/${deploy}" --timeout="$ROLLOUT_TIMEOUT" || rollout_failed "$ns" "app=${deploy}"
# Scaling down leaves the removed pods Terminating for a while: wait until only the wanted pods are
# left, so they neither count in the placement check below nor use CPU during the next measurement.
pods_now() { kubectl -n "$ns" get pods -l "app=${deploy}" -o name | wc -l | tr -d ' '; }
for _ in $(seq 60); do
  [ "$(pods_now)" -eq "$replicas" ] && break
  sleep 2
done
[ "$(pods_now)" -eq "$replicas" ] || die "$(pods_now) ${deploy} pods still present after 120 s; expected ${replicas}"
[ "$replicas" -eq 0 ] && { say "${edition} scaled to 0"; exit 0; }

kubectl -n "$ns" get pods -l "app=${deploy}" -o wide
nodes="$(kubectl -n "$ns" get pods -l "app=${deploy}" \
  -o jsonpath='{range .items[*]}{.spec.nodeName}{" "}{.metadata.deletionTimestamp}{"\n"}{end}' \
  | awk 'NF == 1 { print $1 }' | sort -u | wc -l | tr -d ' ')"
[ "$nodes" -eq "$replicas" ] || die "${replicas} pods on ${nodes} nodes; expected one pod per agent node"

step "Checking http://${host}/"
# Right after a rollout the ingress may still route to the old pod's endpoint (Traefik answers 502/504)
# for a few seconds: retry for up to 30 s, then fail with the last status.
for _ in $(seq 15); do
  code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 --resolve "${host}:80:127.0.0.1" "http://${host}/")"
  [ "$code" = 200 ] && break
  say "GET http://${host}/ -> ${code}; retrying"
  sleep 2
done
[ "$code" = 200 ] || die "GET http://${host}/ returned ${code}"
say "GET http://${host}/ -> 200 (${replicas} pods on ${nodes} nodes)"
