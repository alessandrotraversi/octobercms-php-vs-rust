# Spec: Local Kubernetes Environment

## 1. Technical Overview

A k3d cluster on the benchmark machine (Mac mini, Docker Desktop) runs either edition at 1, 2 or 3
pods behind Traefik, with MariaDB in the cluster (ADR 0018–0020). Scripts create the cluster, build
and push images to the local registry, deploy one edition at a time and seed the data. F11 and F13
use them.

## 2. Scope

**Included:** everything in PRD F12 (cluster, registry, namespaces, Secrets, MariaDB, images, scripts,
mise tasks, sizing check, rollout diagnostics, confirmation on `down`).
**Deferred:** the load-generator Job (`base/load`, F11); E2E (F13).

## 3. Technical Decisions

1. **Base images in `deploy/images.env`**, tags following `mise.toml`, digests appended by
   `scripts/k8s/pin-images.sh` on the benchmark machine (this workspace cannot reach Docker Hub).
   `build.sh`, `deploy.sh` and `cluster.sh up` refuse unpinned images. `check-versions.sh` compares
   the PHP and Rust image tags with `mise.toml` and that both Dockerfiles build `FROM` them.
2. **PHP image, two targets** (`php/Dockerfile`): `fpm` = official PHP-FPM image + `pdo_mysql gd zip
   intl bcmath opcache`, the local October install (minus `auth.json`, `.env`, data, the official demo
   theme), our `themes/demo` and twin plugin, user `www-data`; `nginx` =
   `nginxinc/nginx-unprivileged` with only public asset folders (theme, module and plugin `assets/`).
   nginx serves those folders and sends everything else to `index.php` over FastCGI on
   `127.0.0.1:9000`. Per-Dockerfile `.dockerignore` files keep the context to what each image needs.
3. **Rust image** (`rust/Dockerfile`): `cargo build --release --locked` in the Rust image named in
   `images.env`; runtime Debian slim, user 10001, `themes/demo`, `october-rs serve`.
4. **Registry:** pods pull from `k3d-octoberbench-registry:5050`; the host pushes to its published
   port `localhost:5050` (the same registry). Any other `REGISTRY` is refused before building.
5. **Secrets** (`mariadb`, `october-v4`, `october-rs`) are generated with `openssl rand` and piped to
   `kubectl create secret --from-env-file=/dev/stdin`: never in argv, files or output; kept on re-run.
   `DATABASE_URL` for October RS is assembled from the MariaDB Secret inside the script.
6. **Seeding:** a Job per edition (`base/<edition>/seed-job.yaml`) runs the edition's migrations and
   the shared seed (`october-rs migrate && db:seed`; `php artisan october:migrate && octoberrs:demo-seed`,
   the latter with `APP_ENV=local` so migrations do not wait for a production prompt).
   `deploy.sh` seeds before scaling up, so every run starts from the same rows (ADR 0018).
7. **Manifests:** plain Kustomize; image placeholders (`IMAGE_RUST`, `IMAGE_FPM`, `IMAGE_NGINX`,
   `IMAGE_MARIADB`) are replaced by `scripts/k8s/lib.sh::render`, so applying never edits the
   repository. Replicas in the manifests are 0; `deploy.sh` keeps the live count on apply and then
   scales.
8. **Probes:** startup and readiness `GET /` with the ingress host header; liveness on a TCP port
   (Rust, php-fpm) or `/nginx-health` (nginx).
9. **Verification:** `scripts/k8s/verify.sh` runs the contract checks on the cluster and writes
   `.pids/k8s-verify.txt`.

### Assumptions

- `*.localhost` resolves to 127.0.0.1 for curl on macOS; scripts pass `--resolve` anyway.
- October v4's `october:migrate` creates the `sessions` table used by the database session driver.
- Laravel Rust's `migrate`/`db:seed`/`serve` run on MariaDB through `DATABASE_URL` (ADR 0021); first
  confirmed by this feature's run.

## 4. Component Overview

| Path | Responsibility |
| --- | --- |
| `deploy/images.env` | pinned base images |
| `php/Dockerfile`, `php/Dockerfile.dockerignore`, `php/docker/{php.ini,fpm.conf,nginx.conf}` | PHP edition images |
| `rust/Dockerfile`, `rust/Dockerfile.dockerignore` | Rust edition image |
| `deploy/k8s/base/{namespaces.yaml,db,php,rust,load}`, `deploy/k8s/overlays/{php,rust}` | manifests |
| `scripts/k8s/{lib,cluster,build,deploy,seed,check-versions,pin-images,verify}.sh` | operations |

## 5. Error Handling

Sizing below 8 CPUs / 11 GiB: message, exit 1, nothing created. Rollout over 180 s: `kubectl describe`
and the last 50 log lines per pod, exit 1. Push target other than the k3d registry: refused before
building. `down` without a terminal or without typing `delete`: nothing deleted.

## 6. Data Model

MariaDB databases `october_v4` and `october_rs` (ADR 0019); `october_v4` is created by the init SQL in
`base/db/init/`.

## 7. Testing Strategy

Offline: `shellcheck`, `kustomize build` + `kubeconform -strict` on every overlay and Job, fake
`docker`/`k3d` for the sizing and refusal paths. On the cluster: `scripts/k8s/verify.sh`.
