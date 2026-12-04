#!/usr/bin/env bash
# Install the reference October CMS v4 into php/october (php/README.md, ADR 0016), for fixture
# captures and the benchmark. Safe to run again: finished steps are skipped.
#
# Usage: ./scripts/install-v4.sh
# The October installer asks for the license key: paste OCTOBER_LICENSE_KEY from .env yourself.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
V4="$ROOT/php/october"
RUN=(mise exec --)   # PHP and Composer from mise.toml (ADR 0017)

step() { printf '\n==> %s\n' "$*"; }

step "Checking PHP and Composer from mise"
"${RUN[@]}" php -r 'echo "PHP ", PHP_VERSION, PHP_EOL;'
"${RUN[@]}" composer --version --no-ansi 2>/dev/null | sed -n 1p
# Read the module list once: `php -m | grep -q` breaks under pipefail (grep exits early, php gets SIGPIPE).
MODULES="$("${RUN[@]}" php -m)"
MISSING=()
for ext in pdo_sqlite curl openssl mbstring zip gd SimpleXML; do
  grep -qix "$ext" <<<"$MODULES" || MISSING+=("$ext")
done
if [ "${#MISSING[@]}" -gt 0 ]; then
  echo "install-v4.sh: PHP extensions missing: ${MISSING[*]} (php/README.md)" >&2
  if [[ " ${MISSING[*]} " == *" zip "* ]]; then
    echo "    rebuild PHP with zip: PHP_EXTRA_CONFIGURE_OPTIONS=\"--with-zip\" mise install php@8.4.28 --force" >&2
  fi
  exit 1
fi
echo "PHP extensions: pdo_sqlite curl openssl mbstring zip gd SimpleXML"

if [ -f "$V4/artisan" ]; then
  step "October is already in php/october (skipping download)"
else
  step "Downloading October CMS v4 with Composer (a few minutes)"
  (cd php && "${RUN[@]}" composer create-project october/october october)
fi

if [ -f "$V4/.env" ] && grep -q '^APP_KEY=base64:' "$V4/.env" && [ -d "$V4/storage" ] && ls "$V4"/storage/*.sqlite >/dev/null 2>&1; then
  step "October looks installed already (skipping october:install)"
else
  step "Running the October installer"
  echo "    When it asks for the license key, paste OCTOBER_LICENSE_KEY from the project's .env."
  echo "    Choose SQLite as the database."
  (cd "$V4" && "${RUN[@]}" php artisan october:install)
fi

step "Linking the twin plugin OctoberRs.Demo (F06)"
"$ROOT/scripts/sync-shared.sh"
mkdir -p "$V4/plugins/octoberrs"
if [ ! -e "$V4/plugins/octoberrs/demo" ]; then
  ln -s ../../../plugins/octoberrs/demo "$V4/plugins/octoberrs/demo"
fi
ls -ld "$V4/plugins/octoberrs/demo"

step "Running October migrations (creates the demo tables)"
(cd "$V4" && "${RUN[@]}" php artisan october:migrate)

step "Seeding the demo tables from shared/seed/demo-posts.json"
(cd "$V4" && "${RUN[@]}" php artisan octoberrs:demo-seed)

step "Keeping October's own demo theme as october-demo (private testing only, never committed)"
if [ -d "$V4/themes/demo" ] && [ ! -L "$V4/themes/demo" ]; then
  if [ -e "$V4/themes/october-demo" ]; then
    echo "install-v4.sh: both themes/demo and themes/october-demo exist; move one by hand" >&2; exit 1
  fi
  mv "$V4/themes/demo" "$V4/themes/october-demo"
fi

step "Linking our theme as themes/demo"
if [ ! -e "$V4/themes/demo" ]; then
  ln -s ../../../themes/demo "$V4/themes/demo"
fi
ls -ld "$V4/themes/demo"

step "Checking OCTOBER_V4_PATH in .env"
if grep -q '^OCTOBER_V4_PATH=' .env 2>/dev/null; then
  grep '^OCTOBER_V4_PATH=' .env
else
  printf 'OCTOBER_V4_PATH=%s\n' "$V4" >> .env
  echo "added OCTOBER_V4_PATH=$V4"
fi

step "Activating the demo theme"
THEME_COMMANDS="$(cd "$V4" && "${RUN[@]}" php artisan list theme 2>/dev/null || true)"
if grep -q 'theme:use' <<<"$THEME_COMMANDS"; then
  (cd "$V4" && "${RUN[@]}" php artisan theme:use demo) || echo "    activate 'demo' in the backend: Settings → Front-end theme"
else
  echo "    no theme:use command here; activate 'demo' in the backend: Settings → Front-end theme"
fi

step "Starting October v4"
./scripts/v4.sh start
code="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${OCTOBER_V4_PORT:-8081}/about" || true)"
echo "GET /about → $code"
code="$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:${OCTOBER_V4_PORT:-8081}/blog" || true)"
echo "GET /blog → $code"
echo
echo "Done. Next: ./scripts/check-v4.sh compares October v4 with October RS; scripts/capture-v4.py records fixtures."
