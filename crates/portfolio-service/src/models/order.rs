use chrono::Utc;
use exchange_common::{Order, OrderRequest, OrderStatus};
use rust_decimal::Decimal;
use uuid::Uuid;

pub struct MarketOrder {
    order: Order,
}

impl MarketOrder {
    pub fn new(request: OrderRequest) -> Self {
        Self {
            order: Order {
                id: Uuid::new_v4(),
                user_id: request.user_id,
                symbol: request.symbol.to_uppercase(),
                side: request.side,
                quantity: request.quantity,
                price: None,
                status: OrderStatus::Created,
                reason: None,
                created_at: Utc::now(),
            },
        }
    }

    pub fn reject(request: OrderRequest, reason: &str) -> Self {
        let mut order = Self::new(request);
        order.mark_rejected(reason);
        order
    }

    pub fn set_price(&mut self, price: Decimal) {
        self.order.price = Some(price);
    }

    pub fn mark_executed(&mut self) {
        self.order.status = OrderStatus::Executed;
        self.order.reason = None;
    }

    pub fn mark_rejected(&mut self, reason: &str) {
        self.order.status = OrderStatus::Rejected;
        self.order.reason = Some(reason.to_string());
    }

    pub fn as_order(&self) -> &Order {
        &self.order
    }

    pub fn into_order(self) -> Order {
        self.order
    }
}
