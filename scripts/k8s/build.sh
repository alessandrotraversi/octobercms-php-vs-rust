#!/usr/bin/env bash
# Builds the images and pushes them to the local k3d registry only (F12, ADR 0018).
#   scripts/k8s/build.sh php|rust|load|all   (load = the oha image for the benchmark, F11)
# Tag: short commit hash (+ -dirty). The October v4 images contain October CMS (licensed) and must
# never leave the local registry: any REGISTRY other than the k3d one is refused before building.
source "$(dirname "$0")/lib.sh"

what="${1:-}"
case "$what" in php|rust|load|all) ;; *) die "usage: $0 php|rust|load|all" ;; esac
if [ -n "${REGISTRY:-}" ] && [ "$REGISTRY" != "$REGISTRY_PUSH" ] && [ "$REGISTRY" != "$REGISTRY_IN_CLUSTER" ]; then
  die "refusing to push to ${REGISTRY}: images go only to the local k3d registry (${REGISTRY_IN_CLUSTER})"
fi
registry_exists || die "registry k3d-${REGISTRY_NAME} does not exist; run: mise run k8s:up"
docker port "k3d-${REGISTRY_NAME}" 5000/tcp 2>/dev/null | grep -q ":${REGISTRY_PORT}\$" \
  || die "registry k3d-${REGISTRY_NAME} is not published on port ${REGISTRY_PORT}"
"$ROOT/scripts/k8s/check-versions.sh"
"$ROOT/scripts/sync-shared.sh" --check

TAG="$(image_tag)"
say "tag ${TAG}"

build() {   # build <image name> <dockerfile> [target] [build args...]
  local name="$1" file="$2" target="$3"; shift 3
  local ref="${REGISTRY_PUSH}/${name}:${TAG}"
  step "Building ${name}"
  docker build -f "$file" ${target:+--target "$target"} "$@" -t "$ref" .
  docker push "$ref"
  say "pushed ${REGISTRY_IN_CLUSTER}/${name}:${TAG}"
}

if [ "$what" = php ] || [ "$what" = all ]; then
  require_pinned PHP_IMAGE NGINX_IMAGE COMPOSER_IMAGE
  [ -f php/october/artisan ] || die "no October install in php/october (see php/README.md)"
  build october-v4-fpm php/Dockerfile fpm --build-arg "PHP_IMAGE=${PHP_IMAGE}" --build-arg "NGINX_IMAGE=${NGINX_IMAGE}" --build-arg "COMPOSER_IMAGE=${COMPOSER_IMAGE}"
  build october-v4-nginx php/Dockerfile nginx --build-arg "PHP_IMAGE=${PHP_IMAGE}" --build-arg "NGINX_IMAGE=${NGINX_IMAGE}" --build-arg "COMPOSER_IMAGE=${COMPOSER_IMAGE}"
  # Laravel Octane (ADR 0023): needs the install's auth.json for October's Composer repository,
  # passed as a build secret (never copied into the image).
  [ -f php/october/auth.json ] || die "php/october/auth.json is missing: the octane image runs composer require"
  build october-v4-octane php/Dockerfile octane --secret id=composer_auth,src=php/october/auth.json --build-arg "PHP_IMAGE=${PHP_IMAGE}" --build-arg "NGINX_IMAGE=${NGINX_IMAGE}" --build-arg "COMPOSER_IMAGE=${COMPOSER_IMAGE}"
  build october-v4-nginx-octane php/Dockerfile nginx-octane --build-arg "PHP_IMAGE=${PHP_IMAGE}" --build-arg "NGINX_IMAGE=${NGINX_IMAGE}" --build-arg "COMPOSER_IMAGE=${COMPOSER_IMAGE}"
fi
if [ "$what" = rust ] || [ "$what" = all ]; then
  require_pinned RUST_IMAGE RUNTIME_IMAGE
  build october-rs rust/Dockerfile "" --build-arg "RUST_IMAGE=${RUST_IMAGE}" --build-arg "RUNTIME_IMAGE=${RUNTIME_IMAGE}"
fi
if [ "$what" = load ] || [ "$what" = all ]; then
  require_pinned RUST_IMAGE RUNTIME_IMAGE
  build octoberbench-oha benchmarks/oha.Dockerfile "" --build-arg "RUST_IMAGE=${RUST_IMAGE}" --build-arg "RUNTIME_IMAGE=${RUNTIME_IMAGE}"
fi
