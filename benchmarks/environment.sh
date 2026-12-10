#!/usr/bin/env bash
# Prints the benchmark environment as JSON (F11): machine, Docker VM, cluster component versions,
# image tags and digests, mise.toml versions, and the command. Called by benchmarks/run.sh.
#   benchmarks/environment.sh <image tag> <command>
source "$(dirname "$0")/../scripts/k8s/lib.sh"
tag="$1" command="$2"

sys() { sysctl -n "$1" 2>/dev/null || echo unknown; }
docker_info="$(docker info --format '{{json .}}')"
k3d_version="$(k3d version 2>/dev/null | tr '\n' ';')"
nodes="$(kubectl get nodes -o json)"
images="$(kubectl get pods -A -o jsonpath='{range .items[*]}{range .status.containerStatuses[*]}{.image}{"|"}{.imageID}{"\n"}{end}{end}' | sort -u)"
mise_tools="$(sed -n '/^\[tools\]/,/^\[/p' mise.toml | grep -E '^[a-z"]' || :)"

MODEL="$(sys hw.model)" CPU="$(sys machdep.cpu.brand_string)" MEM="$(sys hw.memsize)" \
NCPU="$(sys hw.ncpu)" OS="$(sw_vers -productVersion 2>/dev/null || uname -sr)" \
DOCKER="$docker_info" K3D="$k3d_version" NODES="$nodes" IMAGES="$images" MISE="$mise_tools" \
FPM="${FPM_MAX_CHILDREN:-2}" PHP_SERVER="${PHP_SERVER:-fpm}" OCTANE_WORKERS="${OCTANE_WORKERS:-2}" \
OCTANE_MAX_REQUESTS="${OCTANE_MAX_REQUESTS:-500}" TAG="$tag" COMMAND="$command" COMMIT="$(git rev-parse HEAD)" IMAGES_ENV="$(cat deploy/images.env)" \
python3 -I - <<'PY'
import json, os
docker = json.loads(os.environ["DOCKER"])
nodes = json.loads(os.environ["NODES"])["items"]
def env(k): return os.environ.get(k, "")
images = {}
for line in env("IMAGES").splitlines():
    image, _, image_id = line.partition("|")
    images[image] = image_id
print(json.dumps({
    "machine": {"model": env("MODEL"), "cpu": env("CPU"), "cpus": env("NCPU"),
                "memory_bytes": env("MEM"), "os": env("OS")},
    "docker": {"server_version": docker.get("ServerVersion"), "operating_system": docker.get("OperatingSystem"),
               "vm_cpus": docker.get("NCPU"), "vm_mem_total_bytes": docker.get("MemTotal")},
    "k3d": env("K3D"),
    "nodes": [{"name": n["metadata"]["name"],
               "roles": sorted(k.split("/")[-1] for k in n["metadata"]["labels"] if k.startswith("node-role.kubernetes.io/")),
               "app": n["metadata"]["labels"].get("octoberbench/role") == "app",
               "kubelet": n["status"]["nodeInfo"]["kubeletVersion"],
               "containerd": n["status"]["nodeInfo"]["containerRuntimeVersion"]} for n in nodes],
    "running_images": images,
    "base_images": env("IMAGES_ENV").splitlines(),
    "image_tag": env("TAG"),
    "php_fpm_max_children": int(env("FPM")),
    "php_server": env("PHP_SERVER"),
    "octane_workers": int(env("OCTANE_WORKERS")),
    "octane_max_requests": int(env("OCTANE_MAX_REQUESTS")),
    "commit": env("COMMIT"),
    "mise_tools": env("MISE").splitlines(),
    "command": env("COMMAND"),
}, indent=2))
PY
