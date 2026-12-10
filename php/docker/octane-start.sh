#!/bin/sh
# Starts October v4 on Laravel Octane (Swoole) for the benchmark (ADR 0023). Worker count and
# recycling come from the october-v4 ConfigMap (scripts/k8s/lib.sh render): OCTANE_WORKERS, default 2,
# like php-fpm's FPM_MAX_CHILDREN; OCTANE_MAX_REQUESTS, default 500, Octane's own default.
set -eu
php artisan package:discover --ansi
php artisan list --raw | grep -q '^octane:start' || { echo "octane-start: laravel/octane is not registered" >&2; exit 1; }
php artisan october:optimize
exec php artisan octane:start --server=swoole --host=127.0.0.1 --port=8000 \
  --workers="${OCTANE_WORKERS:-2}" --task-workers=0 --max-requests="${OCTANE_MAX_REQUESTS:-500}"
