#!/usr/bin/env bash
# Copy the shared component markup and seed into the October v4 twin plugin (ADR 0013).
# October RS embeds shared/ directly; the plugin keeps copies because October loads component
# markup from components/<class in lowercase>/default.htm.
#   ./scripts/sync-shared.sh          copy
#   ./scripts/sync-shared.sh --check  exit 1 and name each differing file
set -euo pipefail
cd "$(dirname "$0")/.."

PLUGIN=php/plugins/octoberrs/demo
PAIRS=(
  "shared/component-markup/blogPosts/default.htm:$PLUGIN/components/blogposts/default.htm"
  "shared/component-markup/blogPost/default.htm:$PLUGIN/components/blogpost/default.htm"
  "shared/component-markup/contactForm/default.htm:$PLUGIN/components/contactform/default.htm"
  "shared/seed/demo-posts.json:$PLUGIN/seed/demo-posts.json"
)

check=false
[[ "${1:-}" == "--check" ]] && check=true

status=0
for pair in "${PAIRS[@]}"; do
  src="${pair%%:*}" dst="${pair#*:}"
  if $check; then
    if ! cmp -s "$src" "$dst"; then
      echo "differs from $src: $dst" >&2
      status=1
    fi
  else
    mkdir -p "$(dirname "$dst")"
    cp "$src" "$dst"
  fi
done

if $check && [[ $status -ne 0 ]]; then
  echo "run ./scripts/sync-shared.sh to copy shared/ into the plugin" >&2
fi
exit $status
