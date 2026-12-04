# syntax=docker/dockerfile:1.7
# Load generator for the benchmark (F11, ADR 0018): oha, built from crates.io with --locked.
# Build context: repository root (benchmarks/oha.Dockerfile.dockerignore keeps it empty).
ARG RUST_IMAGE
ARG RUNTIME_IMAGE
ARG OHA_VERSION=1.17.0

FROM ${RUST_IMAGE} AS build
ARG OHA_VERSION
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo install oha --version "${OHA_VERSION}" --locked --root /out

FROM ${RUNTIME_IMAGE}
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 10001 --user-group --no-create-home --shell /usr/sbin/nologin oha
COPY --from=build /out/bin/oha /usr/local/bin/oha
USER 10001
ENTRYPOINT ["oha"]
