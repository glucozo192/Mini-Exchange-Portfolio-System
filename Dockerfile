FROM rust:1.85-slim AS builder

WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/market-service /usr/local/bin/market-service
COPY --from=builder /app/target/release/portfolio-service /usr/local/bin/portfolio-service
COPY --from=builder /app/target/release/audit-service /usr/local/bin/audit-service

CMD ["portfolio-service"]
