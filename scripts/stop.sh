#!/usr/bin/env bash
# Stop the server started by init.sh. With --clean, also remove local SQLite data and .pids/.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

[ -f .env ] && set -a && . ./.env && set +a
DATABASE="${OCTOBER_RS_DATABASE:-storage/october-rs.sqlite}"
PID_FILE=".pids/backend.pid"

if [ -f "$PID_FILE" ]; then
  PID="$(cat "$PID_FILE")"
  if kill -0 "$PID" 2>/dev/null; then
    # cargo run spawns the binary as a child; stop the children first.
    pkill -TERM -P "$PID" 2>/dev/null || true
    kill -TERM "$PID" 2>/dev/null || true
    echo "stop.sh: stopped pid $PID"
  fi
  rm -f "$PID_FILE"
else
  echo "stop.sh: not running"
fi

if [ "${1:-}" = "--clean" ]; then
  rm -f "$DATABASE" "$DATABASE"-*
  rm -rf .pids
  echo "stop.sh: removed $DATABASE and .pids/"
fi
