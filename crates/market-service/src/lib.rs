pub mod app;
pub mod fixtures;
pub mod grpc;
mod models;
mod repository;
pub mod routes;
mod service;
pub mod state;

use app::ApplicationContextFactory;
use axum::{routing::get, Router};
pub use grpc::GrpcMarketService;
pub use proto_lib::market::market_service_server::MarketServiceServer;

pub fn app() -> Router {
    app_with_state(ApplicationContextFactory::create())
}

pub fn app_with_state(state: app::AppState) -> Router {
    Router::new()
        .route("/health", get(routes::health))
        .route("/symbols", get(routes::symbols))
        .route("/prices", get(routes::prices))
        .route("/prices/:symbol", get(routes::price))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::{Request, StatusCode},
    };
    use exchange_common::Price;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_check_is_ok() {
        let response = app()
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

    #[tokio::test]
    async fn returns_price_for_known_symbol() {
        let response = app()
            .oneshot(
                Request::builder()
                    .uri("/prices/BTC")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let price: Price = serde_json::from_slice(&body).unwrap();
        assert_eq!(price.symbol, "BTC");
    }

    #[tokio::test]
    async fn returns_404_for_unknown_symbol() {
        let response = app()
            .oneshot(
                Request::builder()
                    .uri("/prices/DOGE")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn returns_400_for_invalid_symbol() {
        let response = app()
            .oneshot(
                Request::builder()
                    .uri("/prices/ETH%24")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}
