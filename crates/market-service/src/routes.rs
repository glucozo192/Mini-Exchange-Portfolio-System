use crate::{service::market::MarketServiceError, state::AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};

pub async fn health() -> StatusCode {
    StatusCode::OK
}

pub async fn symbols(State(state): State<AppState>) -> impl IntoResponse {
    (StatusCode::OK, Json(state.market.list_symbols().await))
}

pub async fn prices(State(state): State<AppState>) -> impl IntoResponse {
    (StatusCode::OK, Json(state.market.list_prices().await))
}

pub async fn price(Path(symbol): Path<String>, State(state): State<AppState>) -> impl IntoResponse {
    match state.market.find_price(symbol).await {
        Ok(price) => (StatusCode::OK, Json(price)).into_response(),
        Err(err) => market_error_response(err),
    }
}

fn market_error_response(err: MarketServiceError) -> axum::response::Response {
    match err {
        MarketServiceError::InvalidRequest(err) => {
            (StatusCode::BAD_REQUEST, err.to_string()).into_response()
        }
        MarketServiceError::PriceNotFound(symbol) => {
            (StatusCode::NOT_FOUND, format!("unknown symbol: {symbol}")).into_response()
        }
    }
}
