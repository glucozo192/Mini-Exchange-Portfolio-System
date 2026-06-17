use async_trait::async_trait;
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use exchange_common::{Order, OrderRequest, OrderSide, OrderStatus, Portfolio};
use portfolio_service::{app, run_migrations, MarketClient, MarketClientError};
use rust_decimal::Decimal;
use serde::de::DeserializeOwned;
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::sync::Arc;
use tower::ServiceExt;

const TEST_USER_ID: &str = "00000000-0000-0000-0000-000000000001";

struct FakeMarketClient {
    result: Result<Decimal, MarketClientError>,
}

#[async_trait]
impl MarketClient for FakeMarketClient {
    async fn get_price(&self, _symbol: &str) -> Result<Decimal, MarketClientError> {
        match &self.result {
            Ok(price) => Ok(*price),
            Err(MarketClientError::InvalidRequest(msg)) => {
                Err(MarketClientError::InvalidRequest(msg.clone()))
            }
            Err(MarketClientError::NotFound) => Err(MarketClientError::NotFound),
            Err(MarketClientError::Unavailable(msg)) => {
                Err(MarketClientError::Unavailable(msg.clone()))
            }
        }
    }
}

async fn db() -> PgPool {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://exchange:exchange@localhost:5432/exchange".to_string());
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("connect test database");
    run_migrations(&pool).await.expect("run migrations");
    reset_seed_data(&pool).await;
    pool
}

async fn reset_seed_data(pool: &PgPool) {
    sqlx::query("DELETE FROM orders")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM assets")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM users")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO users (id, cash_balance) VALUES ($1, $2)")
        .bind(uuid::Uuid::parse_str(TEST_USER_ID).unwrap())
        .bind(Decimal::new(10_00000, 2))
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO assets (user_id, symbol, quantity) VALUES ($1, 'ETH', $2)")
        .bind(uuid::Uuid::parse_str(TEST_USER_ID).unwrap())
        .bind(Decimal::new(200, 2))
        .execute(pool)
        .await
        .unwrap();
}

async fn post_order(router: axum::Router, request: OrderRequest) -> (StatusCode, Order) {
    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/orders")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&request).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    (status, read_json(response).await)
}

async fn get_portfolio(router: axum::Router) -> Portfolio {
    let response = router
        .oneshot(
            Request::builder()
                .uri(format!("/portfolio/{TEST_USER_ID}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    read_json(response).await
}

async fn get_order(router: axum::Router, order_id: uuid::Uuid) -> Order {
    let response = router
        .oneshot(
            Request::builder()
                .uri(format!("/orders/{order_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    read_json(response).await
}

async fn read_json<T: DeserializeOwned>(response: axum::response::Response) -> T {
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
#[ignore = "requires a running PostgreSQL DATABASE_URL"]
async fn successful_buy_updates_portfolio() {
    let router = app(
        db().await,
        Arc::new(FakeMarketClient {
            result: Ok(Decimal::new(10000, 2)),
        }),
        None,
    );

    let (status, order) = post_order(
        router.clone(),
        OrderRequest {
            user_id: TEST_USER_ID.to_string(),
            symbol: "ETH".to_string(),
            side: OrderSide::Buy,
            quantity: Decimal::new(300, 2),
        },
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(order.status, OrderStatus::Executed);

    let portfolio = get_portfolio(router).await;
    assert_eq!(portfolio.cash, Decimal::new(9_70000, 2));
    assert_eq!(portfolio.assets["ETH"], Decimal::new(500, 2));
}

#[tokio::test]
#[ignore = "requires a running PostgreSQL DATABASE_URL"]
async fn successful_sell_updates_portfolio() {
    let router = app(
        db().await,
        Arc::new(FakeMarketClient {
            result: Ok(Decimal::new(2_00000, 2)),
        }),
        None,
    );

    let (status, order) = post_order(
        router.clone(),
        OrderRequest {
            user_id: TEST_USER_ID.to_string(),
            symbol: "ETH".to_string(),
            side: OrderSide::Sell,
            quantity: Decimal::new(150, 2),
        },
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(order.status, OrderStatus::Executed);

    let portfolio = get_portfolio(router).await;
    assert_eq!(portfolio.cash, Decimal::new(13_00000, 2));
    assert_eq!(portfolio.assets["ETH"], Decimal::new(50, 2));
}

#[tokio::test]
#[ignore = "requires a running PostgreSQL DATABASE_URL"]
async fn rejects_buy_with_insufficient_cash() {
    let router = app(
        db().await,
        Arc::new(FakeMarketClient {
            result: Ok(Decimal::new(100_00000, 2)),
        }),
        None,
    );

    let (status, order) = post_order(
        router.clone(),
        OrderRequest {
            user_id: TEST_USER_ID.to_string(),
            symbol: "BTC".to_string(),
            side: OrderSide::Buy,
            quantity: Decimal::new(100, 2),
        },
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(order.status, OrderStatus::Rejected);
    assert_eq!(order.reason.as_deref(), Some("insufficient cash balance"));

    let portfolio = get_portfolio(router).await;
    assert_eq!(portfolio.cash, Decimal::new(10_00000, 2));
}

#[tokio::test]
#[ignore = "requires a running PostgreSQL DATABASE_URL"]
async fn rejects_sell_with_insufficient_asset() {
    let router = app(
        db().await,
        Arc::new(FakeMarketClient {
            result: Ok(Decimal::new(1_00000, 2)),
        }),
        None,
    );

    let (status, order) = post_order(
        router.clone(),
        OrderRequest {
            user_id: TEST_USER_ID.to_string(),
            symbol: "ETH".to_string(),
            side: OrderSide::Sell,
            quantity: Decimal::new(300, 2),
        },
    )
    .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(order.status, OrderStatus::Rejected);
    assert_eq!(order.reason.as_deref(), Some("insufficient asset balance"));

    let portfolio = get_portfolio(router).await;
    assert_eq!(portfolio.cash, Decimal::new(10_00000, 2));
    assert_eq!(portfolio.assets["ETH"], Decimal::new(200, 2));
}

#[tokio::test]
#[ignore = "requires a running PostgreSQL DATABASE_URL"]
async fn handles_market_service_failure() {
    let router = app(
        db().await,
        Arc::new(FakeMarketClient {
            result: Err(MarketClientError::Unavailable("timeout".to_string())),
        }),
        None,
    );

    let (status, order) = post_order(
        router,
        OrderRequest {
            user_id: TEST_USER_ID.to_string(),
            symbol: "ETH".to_string(),
            side: OrderSide::Buy,
            quantity: Decimal::new(100, 2),
        },
    )
    .await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(order.status, OrderStatus::Rejected);
    assert!(order
        .reason
        .unwrap()
        .contains("failed to fetch market price"));
}

#[tokio::test]
#[ignore = "requires a running PostgreSQL DATABASE_URL"]
async fn persists_rejected_order_for_unknown_symbol() {
    let router = app(
        db().await,
        Arc::new(FakeMarketClient {
            result: Err(MarketClientError::NotFound),
        }),
        None,
    );

    let (status, order) = post_order(
        router.clone(),
        OrderRequest {
            user_id: TEST_USER_ID.to_string(),
            symbol: "DOGE".to_string(),
            side: OrderSide::Buy,
            quantity: Decimal::new(100, 2),
        },
    )
    .await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(order.status, OrderStatus::Rejected);
    assert_eq!(order.reason.as_deref(), Some("unknown symbol: DOGE"));

    let stored_order = get_order(router, order.id).await;
    assert_eq!(stored_order.status, OrderStatus::Rejected);
    assert_eq!(stored_order.price, None);
    assert_eq!(stored_order.reason.as_deref(), Some("unknown symbol: DOGE"));
}
