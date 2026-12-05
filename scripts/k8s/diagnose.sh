#!/usr/bin/env bash
# Collects the cluster's state for troubleshooting into .pids/k8s-diagnose.txt (no Secret values).
source "$(dirname "$0")/lib.sh"
mkdir -p .pids
exec > >(tee .pids/k8s-diagnose.txt) 2>&1
run() { printf '\n$ %s\n' "$*"; "$@" 2>&1 || printf '(exit %s)\n' "$?"; }
run date -u
run docker info --format '{{.NCPU}} CPUs, MemTotal {{.MemTotal}}, {{.ServerVersion}}'
run docker ps --format '{{.Names}}\t{{.Status}}'
run docker stats --no-stream --format '{{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}'
run kubectl config current-context
run kubectl get nodes -o wide
run kubectl top nodes
run kubectl get pods -A -o wide
run kubectl get events -A --sort-by=.lastTimestamp
for ns in octoberbench-php octoberbench-rust octoberbench-load octoberbench-db; do
  run kubectl -n "$ns" describe pods
done
for pod in $(kubectl -n octoberbench-php get pods -o name 2>/dev/null); do
  run kubectl -n octoberbench-php logs "$pod" -c php-fpm --tail=80
  run kubectl -n octoberbench-php logs "$pod" -c php-fpm --previous --tail=40
  run kubectl -n octoberbench-php logs "$pod" -c nginx --tail=40
done
for pod in $(kubectl -n octoberbench-load get pods -o name 2>/dev/null); do
  run kubectl -n octoberbench-load logs "$pod" --tail=40
done
run kubectl -n octoberbench-load get jobs
