# Multi-stage Dockerfile for Orbis Server (--features full) & Orbis Worker
# Uses cargo-chef to cache Rust dependency compilation across CI/CD builds.

FROM rust:1.85-bookworm AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

FROM chef AS planner
COPY apps/api-rust ./apps/api-rust
WORKDIR /app/apps/api-rust
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
RUN apt-get update -qq && apt-get install --yes --no-install-recommends pkg-config libdbus-1-dev libssl-dev
COPY --from=planner /app/apps/api-rust/recipe.json /app/apps/api-rust/recipe.json
WORKDIR /app/apps/api-rust
RUN cargo chef cook --release --recipe-path recipe.json

COPY apps/api-rust /app/apps/api-rust
RUN cargo build --release -p orbis-server --features full --bin orbis-server \
    && cargo build --release -p orbis-worker --bin orbis-worker

FROM debian:bookworm-slim AS runtime
RUN apt-get update -qq \
    && apt-get install --yes --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home orbis

USER orbis
WORKDIR /home/orbis

COPY --from=builder /app/apps/api-rust/target/release/orbis-server /usr/local/bin/orbis-server
COPY --from=builder /app/apps/api-rust/target/release/orbis-worker /usr/local/bin/orbis-worker

EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/orbis-server"]
