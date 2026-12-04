#!/usr/bin/env bash
# Pulls each base image in deploy/images.env and appends its digest (@sha256:...), so every build and
# deploy uses exactly the same bytes (F12). Run once on the benchmark machine, then commit the file.
source "$(dirname "$0")/lib.sh"

file="$ROOT/deploy/images.env"
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
while IFS= read -r line; do
  if [[ "$line" =~ ^([A-Z_]+_IMAGE)=([^@]+)(@sha256:[0-9a-f]+)?$ ]]; then
    name="${BASH_REMATCH[1]}" ref="${BASH_REMATCH[2]}"
    docker pull --quiet "$ref" >/dev/null
    digest="$(docker image inspect --format '{{range .RepoDigests}}{{println .}}{{end}}' "$ref" | head -1)"
    digest="${digest#*@}"
    [[ "$digest" == sha256:* ]] || die "no digest for $ref"
    printf '%s=%s@%s\n' "$name" "$ref" "$digest" >>"$tmp"
    say "pinned $name=$ref@$digest"
  else
    printf '%s\n' "$line" >>"$tmp"
  fi
done <"$file"
cp "$tmp" "$file"
