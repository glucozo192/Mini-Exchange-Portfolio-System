pub mod routes;
pub mod state;

use axum::{routing::get, Router};
use state::AppState;

pub fn app() -> Router {
    Router::new()
        .route("/health", get(routes::health))
        .route("/events", get(routes::events).post(routes::create_event))
        .with_state(AppState::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use chrono::Utc;
    use exchange_common::{AuditEvent, AuditEventType};
    use tower::ServiceExt;
    use uuid::Uuid;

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
    async fn stores_audit_event() {
        let event = AuditEvent {
            id: Uuid::new_v4(),
            event_type: AuditEventType::OrderCreated,
            order_id: Uuid::new_v4(),
            user_id: "00000000-0000-0000-0000-000000000001".to_string(),
            message: "order created".to_string(),
            created_at: Utc::now(),
        };

        let response = app()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/events")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&event).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::CREATED);
    }
}
