#!/usr/bin/env bash
# Run the quality gates for the Rust edition (rust/). Must pass before any stage reports success.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT/rust"
RUN=(); command -v mise >/dev/null 2>&1 && RUN=(mise exec --)   # versions from mise.toml (ADR 0017)
if [ ! -f Cargo.toml ]; then echo "gates.sh: no Cargo workspace yet (rust/Cargo.toml missing)" >&2; exit 1; fi
${RUN[@]+"${RUN[@]}"} cargo fmt --all -- --check
${RUN[@]+"${RUN[@]}"} cargo clippy --workspace --all-targets -- -D warnings
${RUN[@]+"${RUN[@]}"} cargo test --workspace
if [ -f deny.toml ]; then ${RUN[@]+"${RUN[@]}"} cargo deny check; else echo "gates.sh: rust/deny.toml missing; skipping cargo deny"; fi
echo "gates.sh: all gates passed"
