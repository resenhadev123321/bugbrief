FROM rust:1.94-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates/bugbrief-core ./crates/bugbrief-core
COPY crates/bugbrief-cli ./crates/bugbrief-cli
COPY crates/bugbrief-server ./crates/bugbrief-server
COPY crates/bugbrief-desktop ./crates/bugbrief-desktop
COPY assets ./assets
COPY android/assets/ui ./android/assets/ui
RUN cargo build --locked --release -p bugbrief-server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home --home-dir /home/bugbrief bugbrief \
    && mkdir -p /data/media \
    && chown -R bugbrief:bugbrief /data

COPY --from=builder /app/target/release/bugbrief-server /usr/local/bin/bugbrief-server
USER bugbrief
EXPOSE 8787
ENV BIND_ADDR=0.0.0.0:8787
ENV STORAGE_DIR=/data/media
CMD ["bugbrief-server"]
