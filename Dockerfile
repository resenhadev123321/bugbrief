FROM rust:1.85-slim AS builder
WORKDIR /app
COPY Cargo.toml ./
COPY crates/bugbrief-core ./crates/bugbrief-core
COPY crates/bugbrief-wasm ./crates/bugbrief-wasm
COPY crates/bugbrief-cli ./crates/bugbrief-cli
COPY crates/bugbrief-server ./crates/bugbrief-server
RUN cargo build --release -p bugbrief-server

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/bugbrief-server /usr/local/bin/bugbrief-server
EXPOSE 8787
ENV BIND_ADDR=0.0.0.0:8787
ENV STORAGE_DIR=/data/media
CMD ["bugbrief-server"]
