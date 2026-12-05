# Build stage
FROM rust:1.88-slim AS builder

WORKDIR /app

RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

COPY . .
RUN cargo build --release
RUN cargo build --release -p migration

# Runtime stage
FROM debian:bookworm-slim AS runtime

WORKDIR /app

RUN apt-get update && apt-get install -y \
    ca-certificates \
    curl \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/badminton-tournament-api /app/badminton-tournament-api
COPY --from=builder /app/target/release/migration /app/migration

EXPOSE 3000

CMD ["./badminton-tournament-api"]