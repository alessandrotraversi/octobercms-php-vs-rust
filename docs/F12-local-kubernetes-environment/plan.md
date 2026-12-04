# Implementation Plan: Local Kubernetes Environment

Branch: `feat/F12-k8s` (stacked on F14).

### Phase 1: Images
1. **Base images** - `deploy/images.env`, `pin-images.sh`, `check-versions.sh`.
2. **Dockerfiles** - PHP (fpm + nginx targets) and Rust, with their ignore files and PHP configs.

### Phase 2: Cluster
3. **Manifests** - namespaces, MariaDB, both editions, seed Jobs, overlays.
4. **Scripts** - `cluster.sh`, `build.sh`, `seed.sh`, `deploy.sh` and mise tasks.

### Phase 3: Verification
5. **Offline checks** - lint, schema validation, failure paths with fake tools.
6. **Cluster run** - `verify.sh` on the Mac mini; eval report.
