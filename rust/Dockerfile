# syntax=docker/dockerfile:1.7
# October RS (Rust edition) for the local benchmark cluster (ADR 0018). Build context: repository root.
ARG RUST_IMAGE
ARG RUNTIME_IMAGE

FROM ${RUST_IMAGE} AS build
WORKDIR /src
COPY rust/ rust/
COPY shared/ shared/
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/rust/target \
    cargo build --manifest-path rust/Cargo.toml --release --locked -p october-rs-cli \
 && cp rust/target/release/october-rs /october-rs

FROM ${RUNTIME_IMAGE}
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 10001 --user-group --no-create-home --shell /usr/sbin/nologin october
WORKDIR /app
COPY --from=build /october-rs /usr/local/bin/october-rs
COPY themes/demo/ /app/themes/demo/
USER 10001
ENV OCTOBER_RS_THEME=/app/themes/demo \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8080 \
    APP_ENV=production \
    APP_DEBUG=false
EXPOSE 8080
ENTRYPOINT ["october-rs"]
CMD ["serve"]
