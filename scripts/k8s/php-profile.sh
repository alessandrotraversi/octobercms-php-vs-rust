#!/usr/bin/env bash
# Where does an October v4 request spend its time? Measures, inside a running October v4 pod, with one
# request at a time (no queueing): wall time per request, php-fpm CPU per request (cgroup cpu.stat),
# MariaDB statements and connections per request, DNS and TCP connect time to MariaDB, the size of the
# sessions table and whether the cache folders are writable. Writes .pids/php-profile.txt (no Secrets).
#
# Usage: scripts/k8s/php-profile.sh [requests]   (default 100; deploy php first: deploy.sh php 1)
# shellcheck disable=SC2016  # the single-quoted programs run inside the pods
source "$(dirname "$0")/lib.sh"
N="${1:-100}"
NS=octoberbench-php
mkdir -p .pids
exec > >(tee .pids/php-profile.txt) 2>&1
use_context

pod="$(kubectl -n "$NS" get pods -l app=october-v4 -o name 2>/dev/null | head -1)"
[ -n "$pod" ] || pod="$(kubectl -n "$NS" get pods -o name | head -1)"
[ -n "$pod" ] || die "no October v4 pod; run scripts/k8s/deploy.sh php 1 first"
fpm() { kubectl -n "$NS" exec -i "$pod" -c php-fpm -- "$@"; }
db_status() {
  kubectl -n octoberbench-db exec mariadb-0 -- sh -c \
    'mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" -N -e "SHOW GLOBAL STATUS WHERE Variable_name IN (\"Questions\",\"Com_select\",\"Com_insert\",\"Com_update\",\"Com_delete\",\"Connections\",\"Slow_queries\")"'
}
cpu_usec() { fpm sh -c 'grep "^usage_usec" /sys/fs/cgroup/cpu.stat | cut -d" " -f2'; }

step "pod ${pod#pod/}"
kubectl -n "$NS" get "$pod" -o wide
date -u

step "cache and storage folders (owner, writable by www-data, file count)"
fpm sh -c 'cd /var/www/html; whoami; for d in storage storage/framework/cache storage/framework/sessions storage/cms storage/cms/cache storage/cms/twig storage/cms/combiner; do [ -e "$d" ] || { echo "$d: missing"; continue; }; printf "%s: %s, " "$d" "$(stat -c "%U:%G %a" "$d")"; test -w "$d" && printf "writable, " || printf "NOT writable, "; echo "$(find "$d" -type f 2>/dev/null | wc -l) files"; done'

step "php-fpm log lines mentioning errors (last 200 lines)"
kubectl -n "$NS" logs "$pod" -c php-fpm --tail=200 | grep -iE "error|denied|warning|exception" | tail -20 || echo "(none)"

step "DNS lookup and TCP connect to MariaDB, 20 times each (ms)"
fpm php -r '
$h = getenv("DB_HOST"); $p = (int) getenv("DB_PORT");
echo "resolv.conf: ", trim(str_replace("\n", " | ", @file_get_contents("/etc/resolv.conf"))), "\n";
$d = $c = [];
for ($i = 0; $i < 20; $i++) {
  $t = hrtime(true); $ip = gethostbyname($h); $d[] = (hrtime(true) - $t) / 1e6;
  $t = hrtime(true); $s = @fsockopen($ip, $p, $en, $es, 5); $c[] = (hrtime(true) - $t) / 1e6; if ($s) fclose($s);
}
sort($d); sort($c);
printf("%s -> %s\nDNS     min %.2f  median %.2f  max %.2f\nconnect min %.2f  median %.2f  max %.2f\n",
  $h, $ip, $d[0], $d[10], $d[19], $c[0], $c[10], $c[19]);'

run_sequential() {   # $1 label, $2 keep-cookie (1|0)
  local before_db after_db cpu0 cpu1
  before_db="$(db_status)"; cpu0="$(cpu_usec)"
  fpm php -r '
  $n = (int) $argv[1]; $keep = $argv[2] === "1"; $cookie = ""; $w = [];
  for ($i = 0; $i < $n; $i++) {
    $opts = ["http" => ["header" => "Host: october-v4.localhost\r\n" . ($cookie ? "Cookie: $cookie\r\n" : ""), "ignore_errors" => true]];
    $t = hrtime(true); $body = file_get_contents("http://127.0.0.1:8080/", false, stream_context_create($opts)); $w[] = (hrtime(true) - $t) / 1e6;
    if ($keep && !$cookie) foreach ($http_response_header as $h) if (stripos($h, "Set-Cookie:") === 0) $cookie .= ($cookie ? "; " : "") . trim(explode(";", substr($h, 11))[0]);
  }
  sort($w);
  printf("%s: %d requests, status %s, %d bytes\nwall ms per request: min %.1f  median %.1f  p90 %.1f  max %.1f\n",
    $keep ? "with a session cookie" : "without cookies (like oha)", $n, explode(" ", $http_response_header[0])[1], strlen($body),
    $w[0], $w[intdiv($n, 2)], $w[intdiv($n * 9, 10)], $w[$n - 1]);' -- "$N" "$2"
  cpu1="$(cpu_usec)"; after_db="$(db_status)"
  awk -v n="$N" -v c0="$cpu0" -v c1="$cpu1" 'BEGIN { printf "php-fpm container CPU ms per request: %.1f (includes the PHP client loop)\n", (c1 - c0) / 1000 / n }'
  paste <(printf '%s\n' "$before_db") <(printf '%s\n' "$after_db") |
    awk -v n="$N" '{ printf "MariaDB %-13s per request: %.2f\n", $1, ($4 - $2) / n }'
}

step "warm-up (20 requests, not measured)"
fpm php -r 'for ($i = 0; $i < 20; $i++) file_get_contents("http://127.0.0.1:8080/", false, stream_context_create(["http" => ["header" => "Host: october-v4.localhost\r\n", "ignore_errors" => true]]));'

step "sequential requests to / (one at a time, from inside the pod)"
run_sequential "no cookie" 0
echo
run_sequential "cookie" 1

step "sessions table"
kubectl -n octoberbench-db exec mariadb-0 -- sh -c \
  'mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" -N -e "SELECT COUNT(*) FROM october_v4.sessions; SELECT ROUND((data_length+index_length)/1048576,1) FROM information_schema.tables WHERE table_schema=\"october_v4\" AND table_name=\"sessions\""' \
  | paste - - | awk '{ printf "rows %s, size %s MiB\n", $1, $2 }' || echo "(no sessions table)"

say ""
say "Saved to .pids/php-profile.txt"
