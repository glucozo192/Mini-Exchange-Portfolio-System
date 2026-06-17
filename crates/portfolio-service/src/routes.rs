use crate::{service::order::OrderServiceError, state::AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use exchange_common::OrderRequest;
use std::str::FromStr;
use uuid::Uuid;

pub async fn health() -> StatusCode {
    StatusCode::OK
}

pub async fn get_portfolio(
    Path(user_id): Path<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let user_id = match Uuid::from_str(&user_id) {
        Ok(user_id) => user_id,
        Err(_) => return (StatusCode::BAD_REQUEST, "invalid user_id".to_string()).into_response(),
    };

    match state.portfolio.get_portfolio(user_id).await {
        Ok(Some(portfolio)) => (StatusCode::OK, Json(portfolio)).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, format!("unknown user: {user_id}")).into_response(),
        Err(err) => return (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

pub async fn get_order(
    Path(order_id): Path<Uuid>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    match state.portfolio.get_order(order_id).await {
        Ok(Some(order)) => (StatusCode::OK, Json(order)).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, format!("unknown order: {order_id}")).into_response(),
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()).into_response(),
    }
}

pub async fn create_order(
    State(state): State<AppState>,
    Json(request): Json<OrderRequest>,
) -> impl IntoResponse {
    match state.orders.execute_market_order(request).await {
        Ok(order) => (StatusCode::CREATED, Json(order)).into_response(),
        Err(err) => {
            let status = order_error_status(&err);
            (status, Json(err.into_order())).into_response()
        }
    }
}

fn order_error_status(err: &OrderServiceError) -> StatusCode {
    match err {
        OrderServiceError::InvalidRequest(_) | OrderServiceError::ExecutionFailed(_) => {
            StatusCode::BAD_REQUEST
        }
        OrderServiceError::NotFound(_) => StatusCode::NOT_FOUND,
        OrderServiceError::DependencyUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
        OrderServiceError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}
