#!/usr/bin/env bash
# Serve the reference October CMS v4 (php/october) with `php artisan serve`, for fixture captures only.
# Usage: ./scripts/v4.sh start|stop|status
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
[ -f .env ] && set -a && . ./.env && set +a
V4="${OCTOBER_V4_PATH:-$ROOT/php/october}"
PORT="${OCTOBER_V4_PORT:-8081}"
RUN=(); command -v mise >/dev/null 2>&1 && RUN=(mise exec --)   # versions from mise.toml (ADR 0017)
PID_FILE=".pids/v4.pid"; LOG_FILE=".pids/v4.log"
mkdir -p .pids
running() { [ -f "$PID_FILE" ] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; }
case "${1:-}" in
  start)
    [ -f "$V4/artisan" ] || { echo "v4.sh: no October install at $V4 (see php/README.md)" >&2; exit 1; }
    if running; then echo "v4.sh: already running (pid $(cat "$PID_FILE")) on port $PORT"; exit 0; fi
    (cd "$V4" && nohup ${RUN[@]+"${RUN[@]}"} php artisan serve --host=127.0.0.1 --port="$PORT" >"$ROOT/$LOG_FILE" 2>&1 & echo $! >"$ROOT/$PID_FILE")
    for _ in $(seq 1 40); do
      curl -fsS -o /dev/null "http://127.0.0.1:$PORT/" && { echo "v4.sh: ready on http://127.0.0.1:$PORT"; exit 0; }
      sleep 0.5
    done
    echo "v4.sh: no answer on port $PORT; see $LOG_FILE" >&2; exit 1 ;;
  stop)
    if running; then PID="$(cat "$PID_FILE")"; pkill -TERM -P "$PID" 2>/dev/null; kill -TERM "$PID" 2>/dev/null; echo "v4.sh: stopped pid $PID"; else echo "v4.sh: not running"; fi
    rm -f "$PID_FILE" ;;
  status)
    if running; then echo "v4.sh: running (pid $(cat "$PID_FILE")) on port $PORT"; else echo "v4.sh: not running"; fi ;;
  *) echo "usage: $0 start|stop|status" >&2; exit 2 ;;
esac
