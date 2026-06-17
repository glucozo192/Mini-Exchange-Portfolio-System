# AI Usage

## Tools Used

- OpenAI Codex coding agent in this workspace.
- PowerShell for repository inspection and command execution.

## Key Prompts

- Build the Mini Exchange Portfolio System assignment in Rust.
- Re-plan from a mid/senior backend perspective, starting with technology choices and market-order semantics.
- Use PostgreSQL transactions and row-level locking for portfolio updates.
- Improve service boundaries, error mapping, audit behavior, and documentation.
- Add internal gRPC communication between portfolio-service and market-service while keeping REST APIs public.

## Tasks Delegated To AI

- Scaffold a Cargo workspace with `market-service`, `portfolio-service`, `audit-service`, and a shared `exchange-common` crate.
- Implement Axum service entrypoints and health checks.
- Design PostgreSQL migrations for `users`, `assets`, and `orders`.
- Generate Rust DB structs with `serde` and `sqlx::FromRow`.
- Implement market order execution in `portfolio-service`.
- Add Docker Compose, README, API examples, and test instructions.

## Accepted Output

- Workspace-based Rust project layout.
- Shared DTOs in `exchange-common`.
- `market-service` mocked prices.
- `audit-service` event capture endpoint.
- Docker Compose with PostgreSQL, Redis, and the Rust services.
- Trait-based market and audit clients in `portfolio-service`.
- A `proto-lib` crate with a tonic/prost `GetPrice` contract.
- Short gRPC timeout handling for market price lookup and best-effort audit publishing with visible error reporting.

## Modified Output

- The initial version used in-memory portfolio state. I changed it to PostgreSQL-backed state with migrations because the assignment benefits from an actual data layer.
- The initial version used `f64` for prices, balances, and quantities. I changed financial values to `rust_decimal::Decimal`.
- The initial simple order flow did not need row locks. I changed the database-backed order flow to use PostgreSQL transactions and `SELECT ... FOR UPDATE`.
- The project was refactored from single large files into modules such as `routes`, `state`, `clients`, `models`, and `orders`.
- The portfolio service was updated to distinguish unknown symbols from market-service outages and to persist rejected orders when database constraints allow it.
- The `orders` table was migrated to support nullable prices and rejection reasons.
- The original Portfolio -> Market HTTP integration was replaced with a tonic gRPC client. I kept Axum REST endpoints for public assignment APIs instead of adding a Rust gRPC gateway, because that would add complexity without improving the required reviewer workflow.
- Production `.expect()` calls in service startup paths were replaced with error propagation and context.

## Incorrect AI Output Example And Handling

One incorrect AI-style output was the first portfolio implementation using `f64` for money and in-memory locks only. That is unsafe for a trading or portfolio system because floating-point arithmetic can introduce rounding errors and in-memory locking does not prevent concurrent database double-spend bugs.

I fixed it by:

- Replacing `f64` with `rust_decimal::Decimal`.
- Adding PostgreSQL migrations with non-negative balance and quantity constraints.
- Wrapping order execution in a `sqlx` transaction.
- Locking the user row with `SELECT ... FOR UPDATE` before checking cash.
- Locking the asset row with `SELECT ... FOR UPDATE` before executing SELL orders.

Another AI-suggested direction was to add a full outbox/event-driven audit pipeline together with gRPC. That would be a solid production pattern, but it was too much for this mini assignment. I kept audit best-effort and focused the advanced design effort on the internal gRPC boundary and database consistency.

## Human Review Notes

- `cargo test` should pass without PostgreSQL for unit tests.
- Database-backed portfolio tests are marked `#[ignore]` because they require a running PostgreSQL instance.
- Start Docker Desktop or PostgreSQL locally before running the ignored integration tests from `README.md`.
