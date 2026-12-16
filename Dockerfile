# syntax=docker/dockerfile:1
FROM lukemathwalker/cargo-chef:latest-rust-1.100-bookworm AS chef
WORKDIR /src

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
COPY --from=planner /src/recipe.json recipe.json
# Build dependencies once; this layer is reused until Cargo.lock changes.
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .
RUN cargo build --release -p ferris-app

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /src/target/release/ferris-app /usr/local/bin/ferris-app
ENV RUST_LOG=info
EXPOSE 8080
CMD ["ferris-app"]
