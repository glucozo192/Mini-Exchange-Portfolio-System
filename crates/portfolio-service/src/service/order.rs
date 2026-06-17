use crate::{
    clients::{AuditSink, MarketClient, MarketClientError},
    models::order::MarketOrder,
    repository::portfolio::{OrderExecutionError, PortfolioRepositoryTrait},
    service::audit,
};
use exchange_common::{AuditEventType, Order, OrderRequest};
use rust_decimal::Decimal;
use std::{str::FromStr, sync::Arc};
use thiserror::Error;
use uuid::Uuid;

pub struct OrderService {
    portfolio: Arc<dyn PortfolioRepositoryTrait>,
    market: Arc<dyn MarketClient>,
    audit: Option<Arc<dyn AuditSink>>,
}

impl OrderService {
    pub fn new(
        portfolio: Arc<dyn PortfolioRepositoryTrait>,
        market: Arc<dyn MarketClient>,
        audit: Option<Arc<dyn AuditSink>>,
    ) -> Self {
        Self {
            portfolio,
            market,
            audit,
        }
    }

    pub async fn execute_market_order(
        &self,
        request: OrderRequest,
    ) -> Result<Order, OrderServiceError> {
        if request.quantity <= Decimal::ZERO {
            let order = MarketOrder::reject(request, "quantity must be positive").into_order();
            self.publish(
                &order,
                AuditEventType::OrderRejected,
                "quantity must be positive",
            )
            .await;
            return Err(OrderServiceError::InvalidRequest(order));
        }

        let mut order = MarketOrder::new(request);
        self.publish(
            order.as_order(),
            AuditEventType::OrderCreated,
            "order created",
        )
        .await;

        let price = match self.market.get_price(&order.as_order().symbol).await {
            Ok(price) => price,
            Err(MarketClientError::InvalidRequest(err)) => {
                order.mark_rejected(&err);
                self.persist_rejected_order(order.as_order()).await;
                self.publish_rejection(order.as_order()).await;
                return Err(OrderServiceError::InvalidRequest(order.into_order()));
            }
            Err(MarketClientError::NotFound) => {
                order.mark_rejected(&format!("unknown symbol: {}", order.as_order().symbol));
                self.persist_rejected_order(order.as_order()).await;
                self.publish_rejection(order.as_order()).await;
                return Err(OrderServiceError::NotFound(order.into_order()));
            }
            Err(MarketClientError::Unavailable(err)) => {
                order.mark_rejected(&format!("failed to fetch market price: {err}"));
                self.persist_rejected_order(order.as_order()).await;
                self.publish_rejection(order.as_order()).await;
                return Err(OrderServiceError::DependencyUnavailable(order.into_order()));
            }
        };
        order.set_price(price);

        let user_id = match Uuid::from_str(&order.as_order().user_id) {
            Ok(user_id) => user_id,
            Err(_) => {
                order.mark_rejected("invalid user_id");
                self.persist_rejected_order(order.as_order()).await;
                self.publish_rejection(order.as_order()).await;
                return Err(OrderServiceError::InvalidRequest(order.into_order()));
            }
        };

        match self
            .portfolio
            .execute_order(order.as_order(), user_id, price)
            .await
        {
            Ok(()) => {
                order.mark_executed();
                self.publish(
                    order.as_order(),
                    AuditEventType::OrderExecuted,
                    "order filled",
                )
                .await;
                Ok(order.into_order())
            }
            Err(err) => {
                order.mark_rejected(&err.to_string());
                let service_error = map_execution_error(err, order.into_order());
                self.persist_rejected_order(service_error.order()).await;
                self.publish_rejection(service_error.order()).await;
                Err(service_error)
            }
        }
    }

    async fn publish(&self, order: &Order, event_type: AuditEventType, message: &str) {
        audit::publish(self.audit.as_deref(), order, event_type, message).await;
    }

    async fn publish_rejection(&self, order: &Order) {
        self.publish(
            order,
            AuditEventType::OrderRejected,
            order.reason.as_deref().unwrap_or("order rejected"),
        )
        .await;
    }

    async fn persist_rejected_order(&self, order: &Order) {
        if let Err(err) = self.portfolio.persist_rejected_order(order).await {
            eprintln!("failed to persist rejected order {}: {err}", order.id);
        }
    }
}

#[derive(Debug, Error)]
pub enum OrderServiceError {
    #[error("invalid order request")]
    InvalidRequest(Order),
    #[error("referenced resource was not found")]
    NotFound(Order),
    #[error("required dependency is unavailable")]
    DependencyUnavailable(Order),
    #[error("order execution failed")]
    ExecutionFailed(Order),
    #[error("internal order service error")]
    Internal(Order),
}

impl OrderServiceError {
    pub fn order(&self) -> &Order {
        match self {
            Self::InvalidRequest(order)
            | Self::NotFound(order)
            | Self::DependencyUnavailable(order)
            | Self::ExecutionFailed(order)
            | Self::Internal(order) => order,
        }
    }

    pub fn into_order(self) -> Order {
        match self {
            Self::InvalidRequest(order)
            | Self::NotFound(order)
            | Self::DependencyUnavailable(order)
            | Self::ExecutionFailed(order)
            | Self::Internal(order) => order,
        }
    }
}

fn map_execution_error(err: OrderExecutionError, order: Order) -> OrderServiceError {
    match err {
        OrderExecutionError::UserNotFound => OrderServiceError::NotFound(order),
        OrderExecutionError::InsufficientCash | OrderExecutionError::InsufficientAsset => {
            OrderServiceError::ExecutionFailed(order)
        }
        OrderExecutionError::Database(_) => OrderServiceError::Internal(order),
    }
}
