use crate::state::AppState;
use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use exchange_common::AuditEvent;

pub async fn health() -> StatusCode {
    StatusCode::OK
}

pub async fn events(State(state): State<AppState>) -> impl IntoResponse {
    match state.events.lock() {
        Ok(events) => (StatusCode::OK, Json(events.clone())).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "audit event store is unavailable",
        )
            .into_response(),
    }
}

pub async fn create_event(
    State(state): State<AppState>,
    Json(event): Json<AuditEvent>,
) -> impl IntoResponse {
    match state.events.lock() {
        Ok(mut events) => {
            events.push(event);
            StatusCode::CREATED.into_response()
        }
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "audit event store is unavailable",
        )
            .into_response(),
    }
}
