# shellcheck shell=bash disable=SC2034
# Shared helpers for scripts/k8s/*.sh (F12, ADR 0018). Sourced, not run.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

CLUSTER=octoberbench
REGISTRY_NAME=octoberbench-registry          # k3d prefixes it: k3d-octoberbench-registry
REGISTRY_PORT=5050
# Pods pull from the registry by its in-cluster name; the host pushes to its published port.
REGISTRY_IN_CLUSTER="k3d-${REGISTRY_NAME}:${REGISTRY_PORT}"
REGISTRY_PUSH="localhost:${REGISTRY_PORT}"
NS_DB=octoberbench-db
NS_PHP=octoberbench-php
NS_RUST=octoberbench-rust
ROLLOUT_TIMEOUT=180s

# Tools come from mise.toml (ADR 0017): prefer the shims, fall back to `mise exec`.
if command -v mise >/dev/null 2>&1; then
  for tool in k3d kubectl; do
    command -v "$tool" >/dev/null 2>&1 || eval "$tool() { mise exec -- $tool \"\$@\"; }"
  done
fi

say() { printf '%s\n' "$*"; }
step() { printf '\n==> %s\n' "$*"; }
die() { printf '%s: %s\n' "$(basename "$0")" "$*" >&2; exit 1; }

# shellcheck disable=SC1091
. "$ROOT/deploy/images.env"

# Every base image must carry a digest (pinned by scripts/k8s/pin-images.sh).
require_pinned() {
  local name value
  for name in "$@"; do
    value="${!name}"
    [[ "$value" == *@sha256:* ]] || die "$name=$value is not pinned by digest; run scripts/k8s/pin-images.sh first"
  done
}

# Image tag: short commit hash, plus -dirty when the tree has changes (never `latest`).
image_tag() {
  if [ -n "${IMAGE_TAG:-}" ]; then printf '%s' "$IMAGE_TAG"; return; fi
  local tag
  tag="$(git rev-parse --short HEAD)"
  if [ -n "$(git status --porcelain --untracked-files=no)" ]; then tag="${tag}-dirty"; fi
  printf '%s' "$tag"
}

cluster_exists() { k3d cluster list -o json 2>/dev/null | grep -q "\"name\":\"${CLUSTER}\""; }
registry_exists() { docker container inspect "k3d-${REGISTRY_NAME}" >/dev/null 2>&1; }

use_context() {
  cluster_exists || die "cluster ${CLUSTER} does not exist; run: mise run k8s:up"
  kubectl config use-context "k3d-${CLUSTER}" >/dev/null
}

# Prints what went wrong with a deployment's pods, then exits 1 (no `|| true`).
rollout_failed() {
  local ns="$1" selector="$2"
  say "Rollout did not become ready within ${ROLLOUT_TIMEOUT}." >&2
  kubectl -n "$ns" describe pods -l "$selector" >&2 || :
  local pod
  for pod in $(kubectl -n "$ns" get pods -l "$selector" -o name); do
    say "--- last 50 log lines of ${pod}" >&2
    kubectl -n "$ns" logs "$pod" --all-containers --tail=50 >&2 || :
  done
  exit 1
}

# Renders a manifest with the image placeholders replaced.
# The PHP edition's app and web images for PHP_SERVER (fpm, the default, or octane; ADR 0023).
php_images() {
  case "${PHP_SERVER:-fpm}" in
    fpm) echo "october-v4-fpm october-v4-nginx" ;;
    octane) echo "october-v4-octane october-v4-nginx-octane" ;;
    *) die "PHP_SERVER must be fpm or octane" ;;
  esac
}

render() {
  local app web
  read -r app web <<<"$(php_images)"
  sed -e "s#IMAGE_MARIADB#${MARIADB_IMAGE}#g" \
      -e "s#IMAGE_RUST#${REGISTRY_IN_CLUSTER}/october-rs:${TAG:-none}#g" \
      -e "s#IMAGE_FPM#${REGISTRY_IN_CLUSTER}/october-v4-fpm:${TAG:-none}#g" \
      -e "s#IMAGE_NGINX#${REGISTRY_IN_CLUSTER}/october-v4-nginx:${TAG:-none}#g" \
      -e "s#IMAGE_PHPAPP#${REGISTRY_IN_CLUSTER}/${app}:${TAG:-none}#g" \
      -e "s#IMAGE_PHPWEB#${REGISTRY_IN_CLUSTER}/${web}:${TAG:-none}#g" \
      -e "s#\"\{0,1\}PHP_SERVER_VALUE\"\{0,1\}#\"${PHP_SERVER:-fpm}\"#g" \
      -e "s#\"\{0,1\}OCTANE_WORKERS_VALUE\"\{0,1\}#\"${OCTANE_WORKERS:-2}\"#g" \
      -e "s#\"\{0,1\}OCTANE_MAX_REQUESTS_VALUE\"\{0,1\}#\"${OCTANE_MAX_REQUESTS:-500}\"#g" \
      -e "s#IMAGE_OHA#${REGISTRY_IN_CLUSTER}/octoberbench-oha:${TAG:-none}#g" \
      -e "s#\"\{0,1\}FPM_MAX_CHILDREN_VALUE\"\{0,1\}#\"${FPM_MAX_CHILDREN:-2}\"#g"
}
