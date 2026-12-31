# SMASH FORGE — Dedicated 60 Hz Authoritative Multiplayer Server (Render / Koyeb / Fly.io)
# Builds ONLY smashforge-core + smashforge-server (no Bevy/GPU deps) for fast deploys (~45s).

FROM rust:1-slim-bookworm AS builder
WORKDIR /app

# Copy only the workspace manifest + server/core crates (skipping smashforge-client/Bevy)
COPY Cargo.toml Cargo.loc* ./
COPY crates/smashforge-core ./crates/smashforge-core
COPY crates/smashforge-server ./crates/smashforge-server

# Remove smashforge-client from workspace members so Docker never downloads Bevy
RUN sed -i '/crates\/smashforge-client/d' Cargo.toml

RUN cargo build --release -p smashforge-server

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/smashforge-server /usr/local/bin/smashforge-server

# Render/Koyeb inject $PORT automatically; smashforge-server serves HTTP healthcheck + WebSocket on $PORT
ENV RUST_LOG=info
EXPOSE 10000

CMD ["/usr/local/bin/smashforge-server"]
