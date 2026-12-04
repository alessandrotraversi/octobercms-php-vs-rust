#!/usr/bin/env bash
# Fails when a Dockerfile's language version differs from mise.toml (ADR 0017, F12).
# The base images are named in deploy/images.env; their tags must start with the mise.toml version.
source "$(dirname "$0")/lib.sh"

mise_version() { sed -n "s/^$1 *= *\"\\{0,1\\}\\([0-9][0-9.]*\\).*/\\1/p; s/^$1 *= *{ *version *= *\"\\([0-9.]*\\)\".*/\\1/p" mise.toml | head -1; }
tag_of() { local ref="${1%%@*}"; printf '%s' "${ref##*:}"; }

status=0
check() {
  local lang="$1" image_var="$2" want got
  want="$(mise_version "$lang")"
  got="$(tag_of "${!image_var}")"
  if [ -z "$want" ]; then say "check-versions: no $lang version in mise.toml" >&2; status=1; return; fi
  case "$got" in
    "$want"|"$want"-*) say "ok   $lang $want ($image_var=${!image_var%%@*})" ;;
    *) say "FAIL $lang: mise.toml has $want, $image_var uses tag $got" >&2; status=1 ;;
  esac
}
check php PHP_IMAGE
check rust RUST_IMAGE
grep -q 'ARG PHP_IMAGE' php/Dockerfile && grep -q 'FROM ${PHP_IMAGE}' php/Dockerfile || { say "FAIL php/Dockerfile does not build FROM \${PHP_IMAGE}" >&2; status=1; }
grep -q 'ARG RUST_IMAGE' rust/Dockerfile && grep -q 'FROM ${RUST_IMAGE}' rust/Dockerfile || { say "FAIL rust/Dockerfile does not build FROM \${RUST_IMAGE}" >&2; status=1; }
exit $status
