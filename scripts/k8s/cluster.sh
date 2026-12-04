#!/usr/bin/env bash
# Local benchmark cluster (F12, ADR 0018-0020).
#   scripts/k8s/cluster.sh up      registry, cluster (1 server + 3 agents), namespaces, Secrets, MariaDB
#   scripts/k8s/cluster.sh status  what exists
#   scripts/k8s/cluster.sh down    deletes cluster, registry and MariaDB data (asks first)
# Idempotent: `up` only creates what is missing and never rotates existing Secrets.
source "$(dirname "$0")/lib.sh"

MIN_CPUS=8
MIN_MEM_BYTES=$((11 * 1024 * 1024 * 1024))   # Docker Desktop at 12 GB reports about 11.7 GiB
# A new cluster pulls the k3s system images and MariaDB inside its nodes (their containerd does not
# share the host's Docker images): on a slow link that takes minutes, far beyond ROLLOUT_TIMEOUT.
FIRST_PULL_TIMEOUT=900s

sizing() {
  local cpus mem
  read -r cpus mem < <(docker info --format '{{.NCPU}} {{.MemTotal}}') || die "Docker is not running"
  if (( cpus < MIN_CPUS || mem < MIN_MEM_BYTES )); then
    die "Docker has ${cpus} CPUs / $((mem / 1024 / 1024 / 1024)) GB; the benchmark cluster needs at least ${MIN_CPUS} CPUs / 12 GB (Docker Desktop: Settings → Resources)"
  fi
  say "Docker VM: ${cpus} CPUs, $((mem / 1024 / 1024)) MiB (needs ${MIN_CPUS} CPUs, 11 GiB)"
}

# Creates a Secret from KEY=value lines on stdin unless it exists; values never reach argv or files.
secret() {
  local ns="$1" name="$2"
  if kubectl -n "$ns" get secret "$name" >/dev/null 2>&1; then
    say "exists   secret ${ns}/${name} (kept)"
    cat >/dev/null
  else
    kubectl -n "$ns" create secret generic "$name" --from-env-file=/dev/stdin >/dev/null
    say "created  secret ${ns}/${name}"
  fi
}

secret_value() { kubectl -n "$1" get secret "$2" -o "jsonpath={.data.$3}" | base64 --decode; }
app_key() { printf 'base64:%s' "$(openssl rand -base64 32)"; }

# k3s installs Traefik with a Helm job and re-runs it after the HelmChartConfig: wait until every
# Traefik pod is ready on the server node.
traefik_on_server() {
  local server deadline nodes ready
  server="$(kubectl get nodes -l node-role.kubernetes.io/control-plane=true -o jsonpath='{.items[0].metadata.name}')"
  deadline=$((SECONDS + ${FIRST_PULL_TIMEOUT%s}))
  while (( SECONDS < deadline )); do
    nodes="$(kubectl -n kube-system get pods -l app.kubernetes.io/name=traefik -o jsonpath='{range .items[*]}{.spec.nodeName}{"\n"}{end}' 2>/dev/null | sort -u)"
    ready="$(kubectl -n kube-system get pods -l app.kubernetes.io/name=traefik -o jsonpath='{range .items[*]}{.status.containerStatuses[0].ready}{"\n"}{end}' 2>/dev/null | sort -u)"
    if [ "$nodes" = "$server" ] && [ "$ready" = true ]; then
      say "Traefik ready on ${server}"
      return 0
    fi
    sleep 5
  done
  rollout_failed kube-system app.kubernetes.io/name=traefik
}

up() {
  sizing
  require_pinned MARIADB_IMAGE
  step "Registry"
  if registry_exists; then say "exists   registry k3d-${REGISTRY_NAME} (port ${REGISTRY_PORT})"
  else k3d registry create "$REGISTRY_NAME" --port "$REGISTRY_PORT"; fi

  step "Cluster"
  if cluster_exists; then say "exists   cluster ${CLUSTER}"
  else
    k3d cluster create "$CLUSTER" --servers 1 --agents 3 \
      --registry-use "$REGISTRY_IN_CLUSTER" \
      -p "80:80@loadbalancer" \
      --k3s-node-label "octoberbench/role=app@agent:*" \
      --wait
  fi
  kubectl config use-context "k3d-${CLUSTER}" >/dev/null
  kubectl get nodes -o wide
  say "waiting for the k3s storage provisioner and DNS (first start pulls their images)"
  kubectl -n kube-system wait --for=condition=available deploy/local-path-provisioner deploy/coredns \
    --timeout="$FIRST_PULL_TIMEOUT"

  step "Namespaces"
  kubectl apply -f deploy/k8s/base/namespaces.yaml

  step "Traefik on the server node"
  kubectl apply -f deploy/k8s/base/traefik-config.yaml
  traefik_on_server

  step "Secrets (generated with openssl rand, created in the cluster only)"
  secret "$NS_DB" mariadb <<<"root-password=$(openssl rand -hex 24)
username=october
password=$(openssl rand -hex 24)"
  local db_user db_password
  db_user="$(secret_value "$NS_DB" mariadb username)"
  db_password="$(secret_value "$NS_DB" mariadb password)"
  secret "$NS_PHP" october-v4 <<<"APP_KEY=$(app_key)
DB_USERNAME=${db_user}
DB_PASSWORD=${db_password}"
  secret "$NS_RUST" october-rs <<<"APP_KEY=$(app_key)
DATABASE_URL=mysql://${db_user}:${db_password}@mariadb.${NS_DB}.svc.cluster.local:3306/october_rs"
  unset db_password

  step "MariaDB"
  kubectl kustomize deploy/k8s/base/db | render | kubectl apply -f -
  kubectl -n "$NS_DB" rollout status statefulset/mariadb --timeout="$FIRST_PULL_TIMEOUT" || rollout_failed "$NS_DB" app=mariadb
  status
}

status() {
  step "Status"
  if registry_exists; then say "registry  k3d-${REGISTRY_NAME} on port ${REGISTRY_PORT}"; else say "registry  missing"; fi
  if ! cluster_exists; then say "cluster   missing"; return 0; fi
  say "cluster   ${CLUSTER}"
  kubectl --context "k3d-${CLUSTER}" get nodes -L octoberbench/role
  kubectl --context "k3d-${CLUSTER}" get ns | grep -E '^octoberbench-' || :
  kubectl --context "k3d-${CLUSTER}" -n "$NS_DB" get statefulset,pvc 2>/dev/null || :
  kubectl --context "k3d-${CLUSTER}" get secrets -A --field-selector type=Opaque 2>/dev/null | grep -E 'octoberbench-' || :
  kubectl --context "k3d-${CLUSTER}" get deploy -n "$NS_PHP" 2>/dev/null || :
  kubectl --context "k3d-${CLUSTER}" get deploy -n "$NS_RUST" 2>/dev/null || :
}

down() {
  step "This deletes"
  if cluster_exists; then say "  the k3d cluster ${CLUSTER} (all nodes, workloads and Secrets)"
    say "  the MariaDB volume inside it (all data in october_v4 and october_rs)"; fi
  if registry_exists; then say "  the registry k3d-${REGISTRY_NAME} and the images pushed to it"; fi
  if ! cluster_exists && ! registry_exists; then say "  nothing: no cluster and no registry"; return 0; fi
  if [ ! -t 0 ]; then die "not deleting without confirmation (run it in a terminal)"; fi
  local answer
  read -r -p "Type 'delete' to confirm: " answer
  [ "$answer" = "delete" ] || { say "Nothing deleted."; return 0; }
  if cluster_exists; then k3d cluster delete "$CLUSTER"; fi
  if registry_exists; then k3d registry delete "k3d-${REGISTRY_NAME}"; fi
}

case "${1:-}" in
  up) up ;;
  down) down ;;
  status) status ;;
  *) die "usage: $0 up|down|status" ;;
esac
