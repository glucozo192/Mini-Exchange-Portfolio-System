use crate::clients::AuditSink;
use chrono::Utc;
use exchange_common::{AuditEvent, AuditEventType, Order};
use uuid::Uuid;

pub async fn publish(
    audit: Option<&dyn AuditSink>,
    order: &Order,
    event_type: AuditEventType,
    message: &str,
) {
    let Some(audit) = audit else {
        return;
    };

    if let Err(err) = audit
        .publish(AuditEvent {
            id: Uuid::new_v4(),
            event_type,
            order_id: order.id,
            user_id: order.user_id.clone(),
            message: message.to_string(),
            created_at: Utc::now(),
        })
        .await
    {
        eprintln!("audit publish failed for order {}: {err}", order.id);
    }
}
