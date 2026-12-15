# Build
FROM rust:1.100-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p ferris-app

# Run
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /src/target/release/ferris-app /usr/local/bin/ferris-app
ENV RUST_LOG=info
EXPOSE 8080
CMD ["ferris-app"]
