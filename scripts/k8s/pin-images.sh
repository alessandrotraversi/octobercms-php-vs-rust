#!/usr/bin/env bash
# Pulls each base image in deploy/images.env and appends its digest (@sha256:...), so every build and
# deploy uses exactly the same bytes (F12). Run once on the benchmark machine, then commit the file.
source "$(dirname "$0")/lib.sh"
# macOS has no `timeout`: give `docker info` 10 s in the background.
docker info >/dev/null 2>&1 &
probe=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$probe" 2>/dev/null || break; sleep 1; done
if kill -0 "$probe" 2>/dev/null; then kill "$probe" 2>/dev/null; die "Docker does not answer; start Docker Desktop and try again"; fi
wait "$probe" || die "Docker is not running; start Docker Desktop and try again"

file="$ROOT/deploy/images.env"
tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
while IFS= read -r line; do
  if [[ "$line" =~ ^([A-Z_]+_IMAGE)=([^@]+)(@sha256:[0-9a-f]+)?$ ]]; then
    name="${BASH_REMATCH[1]}" ref="${BASH_REMATCH[2]}"
    say "pulling ${ref} (the Rust image is about 1.5 GB the first time)"
    docker pull "$ref"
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
