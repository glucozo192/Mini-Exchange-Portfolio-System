mod app;
pub mod clients;
mod models;
mod repository;
mod routes;
mod service;
mod state;

use axum::{
    routing::{get, post},
    Router,
};
use sqlx::PgPool;
use std::sync::Arc;

use app::ApplicationContextFactory;
pub use clients::{
    AuditSink, AuditSinkError, GrpcMarketClient, HttpAuditSink, MarketClient, MarketClientError,
};

pub async fn run_migrations(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}

pub fn app(db: PgPool, market: Arc<dyn MarketClient>, audit: Option<Arc<dyn AuditSink>>) -> Router {
    Router::new()
        .route("/health", get(routes::health))
        .route("/portfolio/:user_id", get(routes::get_portfolio))
        .route("/orders", post(routes::create_order))
        .route("/orders/:order_id", get(routes::get_order))
        .with_state(ApplicationContextFactory::create(db, market, audit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use rust_decimal::Decimal;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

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

    fn test_app() -> Router {
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://exchange:exchange@localhost:5432/exchange")
            .expect("lazy pool");
        app(
            db,
            Arc::new(FakeMarketClient {
                result: Ok(Decimal::new(10000, 2)),
            }),
            None,
        )
    }

    #[tokio::test]
    async fn health_check_is_ok() {
        let response = test_app()
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }
}
