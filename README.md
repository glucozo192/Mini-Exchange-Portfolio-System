# Mini Exchange Portfolio System

Small Rust backend for a simplified trading platform. It contains three REST-facing services plus an internal gRPC contract between Portfolio and Market:

- `market-service`: serves supported symbols and mocked prices.
- `portfolio-service`: accepts market orders and updates PostgreSQL-backed portfolios.
- `audit-service`: stores order lifecycle events in memory.

Each service exposes `GET /health`.

## Tech Stack Decisions

This project is implemented as a Rust workspace so shared API types can live in one crate while each service remains independently runnable. The main choices are:

- **Axum + Tokio** for lightweight async HTTP services with explicit routing and simple testability.
- **SQLx + PostgreSQL** for portfolio state because cash, asset, and order writes must be transactional.
- **rust_decimal** for cash, price, and quantity values to avoid floating-point rounding errors.
- **tonic + prost** for internal Portfolio -> Market gRPC calls with a protobuf contract.
- **Reqwest** for optional best-effort audit HTTP publishing.
- **Docker Compose** for a reviewer-friendly local environment with all services and PostgreSQL wired together.

The public APIs stay REST because that is what the assignment asks reviewers to call. gRPC is used only for internal service-to-service price lookup. The design intentionally avoids Kafka, Redis-backed queues, event sourcing, and a real matching engine because the assignment asks for market orders only. The focus is correctness around portfolio mutations, error handling, and service boundaries.

## Market Order Model

A market order executes immediately at the current market price. In a real exchange, this would consume available liquidity from an order book and may involve partial fills, fees, slippage, and settlement. For this assignment, the market service returns a static mocked price and the portfolio service applies the full order atomically.

BUY flow:

```text
POST /orders BUY ETH quantity=1
portfolio-service -> market-service: fetch ETH price over gRPC
portfolio-service: check cash balance
portfolio-service: deduct cash, add ETH, insert FILLED order in one DB transaction
portfolio-service -> audit-service: ORDER_CREATED, ORDER_EXECUTED
```

SELL flow:

```text
POST /orders SELL ETH quantity=1
portfolio-service -> market-service: fetch ETH price over gRPC
portfolio-service: check ETH balance
portfolio-service: deduct ETH, add cash, insert FILLED order in one DB transaction
portfolio-service -> audit-service: ORDER_CREATED, ORDER_EXECUTED
```

Rejected orders do not mutate the portfolio. Rejections caused by known business cases, such as insufficient balance or unknown symbols, are returned to the client and persisted when the user/order data is valid enough to satisfy database constraints.

## Architecture

The workspace follows a layered service architecture. HTTP handlers stay thin, business use cases live in `service`, storage details live behind repository traits, and outbound service calls live behind client traits.

```text
client
  -> portfolio-service :3002
       -> market-service :50051 over gRPC for prices
       -> audit-service  :3003 for ORDER_CREATED / ORDER_EXECUTED / ORDER_REJECTED
       -> postgres        :5432 for users/assets/orders
  -> market-service :3001 REST for public symbols/prices demo endpoints
```

```mermaid
flowchart LR
    Client[API Client] --> Portfolio[portfolio-service]
    Client -->|REST symbols/prices| Market[market-service]
    Portfolio -->|gRPC GetPrice| Market
    Portfolio -->|POST /events| Audit[audit-service]
    Portfolio -->|SQL transaction| Postgres[(PostgreSQL)]

    Market --> StaticPrices[Static mocked prices]
    Audit --> Memory[(In-memory events)]
```

## Project Layout

```text
crates/
  exchange-common/        shared API DTOs and domain structs
  proto-lib/              generated tonic/prost gRPC contract
  market-service/         mocked symbols/prices with repository + service layers
  portfolio-service/      order execution use cases, database repositories, outbound clients
  audit-service/          in-memory audit event capture
```

Service crate layout:

```text
src/
  app/                    dependency composition and AppState
  models/                 service-local entities and row/data models
  repository/             low-level storage traits and implementations
  service/                high-level business use cases
  clients/                outbound client traits and implementations
  routes.rs               Axum HTTP handlers
  state.rs                compatibility re-export for AppState
  lib.rs                  router wiring and public crate API
```

`market-service` uses the same shape without `clients/` because its current data source is an in-memory fixture-backed repository.

## Portfolio Service Modules

```mermaid
flowchart TD
    Main[main.rs] --> Lib[lib.rs router wiring]
    Lib --> App[app/ApplicationContextFactory]
    App --> Routes[routes.rs HTTP handlers]
    App --> OrderService[service/order.rs OrderService]
    App --> PortfolioRepo[repository/portfolio.rs PortfolioRepositoryTrait]
    OrderService --> MarketClient[clients/mod.rs MarketClient]
    OrderService --> AuditSink[clients/mod.rs AuditSink]
    OrderService --> MarketOrder[models/order.rs MarketOrder entity]
    PortfolioRepo --> Rows[models/rows.rs SQLx row models]
    PortfolioRepo --> DB[(PostgreSQL)]
    MarketClient --> MarketGrpc[market-service gRPC API]
    AuditSink --> AuditHTTP[audit-service HTTP API]
```

Module responsibilities:

- `app/app.rs`: composes repositories, services, and clients into `AppState`.
- `routes.rs`: validates path/body shape and maps service errors to HTTP responses.
- `service/order.rs`: owns market-order use case orchestration and business error mapping.
- `service/audit.rs`: builds audit events and publishes them best-effort.
- `repository/portfolio.rs`: owns PostgreSQL reads/writes and transaction boundaries behind `PortfolioRepositoryTrait`.
- `clients/mod.rs`: isolates outbound gRPC/HTTP integrations behind `MarketClient` and `AuditSink` traits.
- `models/order.rs`: contains the `MarketOrder` entity and its state transitions.
- `models/rows.rs`: contains SQLx row structs used only by the repository layer.

## Market Service Modules

```mermaid
flowchart TD
    Routes[routes.rs HTTP handlers] --> MarketService[service/market.rs MarketService]
    Grpc[grpc.rs tonic GetPrice] --> MarketService
    MarketService --> MarketRepo[repository/market.rs MarketRepositoryTrait]
    MarketRepo --> Catalog[models/catalog.rs MarketCatalog]
    MarketRepo --> Fixtures[fixtures.rs mocked data]
```

Module responsibilities:

- `app/app.rs`: creates the in-memory market repository and service.
- `models/catalog.rs`: represents the symbol/price catalog and lookup behavior.
- `repository/market.rs`: exposes `MarketRepositoryTrait` and the fixture-backed implementation.
- `service/market.rs`: exposes market use cases to HTTP routes.
- `grpc.rs`: exposes the same market use case through tonic `GetPrice`.
- `routes.rs`: maps HTTP requests to market service calls.

## Order Execution Sequence

```mermaid
sequenceDiagram
    participant C as Client
    participant R as portfolio routes.rs
    participant O as OrderService
    participant M as MarketClient
    participant P as PortfolioRepository
    participant DB as PostgreSQL
    participant A as AuditSink

    C->>R: POST /orders
    R->>O: execute_market_order(request)
    O->>A: ORDER_CREATED
    O->>M: get_price(symbol)
    M-->>O: price or error

    alt market unavailable
        O->>P: persist REJECTED when possible
        P->>DB: insert rejected order
        O->>A: ORDER_REJECTED
        O-->>R: 503 / 404 with rejected order
    else price found
        O->>P: execute_order(order, user_id, price)
        P->>DB: BEGIN
        P->>DB: SELECT user/asset FOR UPDATE
        P->>DB: update cash/assets
        P->>DB: insert FILLED order
        P->>DB: COMMIT
        O->>A: ORDER_EXECUTED
        O-->>R: 201 with executed order
    end

    R-->>C: JSON order response
```

Portfolio data is stored in PostgreSQL. The migration seeds this default portfolio:

```json
{
  "user_id": "00000000-0000-0000-0000-000000000001",
  "cash": 10000.0,
  "assets": {
    "BTC": 0.25,
    "ETH": 2.0
  }
}
```

## Order Execution Guarantees

- Cash, asset, and filled-order writes are committed in a single PostgreSQL transaction.
- Failed BUY/SELL balance checks roll back any in-flight transaction.
- Portfolio uses a 2-second timeout for market gRPC calls.
- Market-service failures return `503 Service Unavailable`; unknown symbols return `404 Not Found`.
- Audit publishing is best-effort: an audit outage is logged but does not fail a valid order.

## API

### Market Service

```bash
curl http://localhost:3001/symbols
curl http://localhost:3001/prices
curl http://localhost:3001/prices/BTC
curl http://localhost:3001/health
```

### Portfolio Service

```bash
curl http://localhost:3002/portfolio/00000000-0000-0000-0000-000000000001
```

Create a BUY order:

```bash
curl -X POST http://localhost:3002/orders \
  -H "content-type: application/json" \
  -d '{"user_id":"00000000-0000-0000-0000-000000000001","symbol":"ETH","side":"BUY","quantity":1.0}'
```

Create a SELL order:

```bash
curl -X POST http://localhost:3002/orders \
  -H "content-type: application/json" \
  -d '{"user_id":"00000000-0000-0000-0000-000000000001","symbol":"ETH","side":"SELL","quantity":0.5}'
```

Get an order:

```bash
curl http://localhost:3002/orders/<order-id>
curl http://localhost:3002/health
```

### Audit Service

```bash
curl http://localhost:3003/events
curl http://localhost:3003/health
```

## Setup

Prerequisites:

- Rust 1.85+
- Docker + Docker Compose for the simplest full-stack run
- PostgreSQL 15+ if running services directly without Docker Compose

The portfolio service runs database migrations on startup through `run_migrations`.

## Run With Docker Compose

```bash
docker compose up --build
```

Services are exposed on:

- Market: `http://localhost:3001`
- Market gRPC: `localhost:50051`
- Portfolio: `http://localhost:3002`
- Audit: `http://localhost:3003`
- PostgreSQL: `localhost:5432`, database/user/password all `exchange`
- Redis: `localhost:6379` (available in compose for extension work; the current services do not require it)

## Run Locally

Start PostgreSQL first, then run the services. The market and audit services have no required environment variables except optional `PORT`; market-service also accepts optional `GRPC_PORT`.

```bash
cargo run -p market-service
cargo run -p audit-service
DATABASE_URL=postgres://exchange:exchange@localhost:5432/exchange MARKET_GRPC_URL=http://localhost:50051 AUDIT_SERVICE_URL=http://localhost:3003 cargo run -p portfolio-service
```

PowerShell:

```powershell
$env:MARKET_GRPC_URL="http://localhost:50051"
$env:AUDIT_SERVICE_URL="http://localhost:3003"
$env:DATABASE_URL="postgres://exchange:exchange@localhost:5432/exchange"
cargo run -p portfolio-service
```

Environment variables:

- `PORT`: listen port for each service. Defaults: market `3001`, portfolio `3002`, audit `3003`.
- `GRPC_PORT`: market-service gRPC listen port. Defaults to `50051`.
- `DATABASE_URL`: PostgreSQL connection for portfolio-service. Defaults to `postgres://exchange:exchange@localhost:5432/exchange`.
- `MARKET_GRPC_URL`: portfolio-service market dependency URL. For local runs use `http://localhost:50051`.
- `AUDIT_SERVICE_URL`: optional audit-service dependency URL. If omitted, orders still execute and audit publishing is disabled.

## Tests

```bash
cargo test
```

The portfolio tests cover:

- successful BUY
- successful SELL
- insufficient cash
- insufficient asset
- market service failure handling
- rejected unknown-symbol order persistence
- portfolio state after executed and rejected trades

Database-backed order flow tests are marked `#[ignore]` because they need PostgreSQL:

```bash
DATABASE_URL=postgres://exchange:exchange@localhost:5432/exchange cargo test -p portfolio-service --test order_flow -- --ignored
```

PowerShell:

```powershell
$env:DATABASE_URL="postgres://exchange:exchange@localhost:5432/exchange"
cargo test -p portfolio-service --test order_flow -- --ignored
```

With Docker Compose:

```bash
docker compose run --rm test-runner cargo test
docker compose run --rm test-runner cargo test -p portfolio-service --test order_flow -- --ignored
```
