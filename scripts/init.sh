#!/usr/bin/env bash
# Build october-rs-cli and start `serve` in the background.
# Writes .pids/backend.pid and .pids/backend.log (read by the FDD evaluator and the tmux wave scripts).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

[ -f .env ] && set -a && . ./.env && set +a

RUN=(); command -v mise >/dev/null 2>&1 && RUN=(mise exec --)   # versions from mise.toml (ADR 0017)
PORT="${OCTOBER_RS_PORT:-8080}"
THEME="${OCTOBER_RS_THEME:-themes/demo}"
DATABASE="${OCTOBER_RS_DATABASE:-storage/october-rs.sqlite}"
PID_FILE=".pids/backend.pid"
LOG_FILE=".pids/backend.log"

if [ ! -f rust/Cargo.toml ]; then
  echo "init.sh: no Cargo workspace yet (rust/Cargo.toml missing); nothing to start." >&2
  exit 1
fi

mkdir -p .pids storage

# The binary reads Laravel Rust's own variables (ADR 0021); derive them from the script conveniences.
export OCTOBER_RS_THEME="$THEME"
export SERVER_HOST="${SERVER_HOST:-127.0.0.1}"
export SERVER_PORT="$PORT"
export APP_URL="${APP_URL:-http://127.0.0.1:$PORT}"
export DATABASE_URL="${DATABASE_URL:-sqlite://$ROOT/$DATABASE?mode=rwc}"
export SESSION_DRIVER="${SESSION_DRIVER:-cookie}"
BIN="${CARGO_TARGET_DIR:-rust/target}/release/october-rs"   # honours CARGO_TARGET_DIR

if [ -f "$PID_FILE" ] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
  echo "init.sh: october-rs already running (pid $(cat "$PID_FILE")) on port $PORT"
  exit 0
fi

echo "init.sh: building october-rs-cli (release)"
${RUN[@]+"${RUN[@]}"} cargo build --manifest-path rust/Cargo.toml --release -p october-rs-cli

echo "init.sh: migrating, seeding and starting on http://127.0.0.1:$PORT (theme $THEME, db $DATABASE)"
: >"$LOG_FILE"
if [ -z "${APP_KEY:-}" ]; then
  # First run: Laravel Rust writes APP_KEY into .env (session cookies and CSRF, ADR 0020/0021).
  "$BIN" key:generate >>"$LOG_FILE" 2>&1
  set -a; . ./.env; set +a
fi
"$BIN" migrate --force >>"$LOG_FILE" 2>&1   # Laravel Rust console command (ADR 0021)
"$BIN" db:seed --force >>"$LOG_FILE" 2>&1
nohup "$BIN" serve >>"$LOG_FILE" 2>&1 &
echo $! >"$PID_FILE"

for _ in $(seq 1 60); do
  if curl -fsS -o /dev/null "http://127.0.0.1:$PORT/"; then
    echo "init.sh: ready"
    exit 0
  fi
  if ! kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
    echo "init.sh: server exited; see $LOG_FILE" >&2
    tail -n 40 "$LOG_FILE" >&2
    exit 1
  fi
  sleep 0.5
done

echo "init.sh: server did not answer on port $PORT within 30s; see $LOG_FILE" >&2
exit 1
