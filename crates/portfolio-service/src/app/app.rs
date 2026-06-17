use sqlx::PgPool;
use std::sync::Arc;

use crate::{
    clients::{AuditSink, MarketClient},
    repository::portfolio::{PgPortfolioRepository, PortfolioRepositoryTrait},
    service::order::OrderService,
};

#[derive(Clone)]
pub struct AppState {
    pub portfolio: Arc<dyn PortfolioRepositoryTrait>,
    pub orders: Arc<OrderService>,
}

pub struct ApplicationContextFactory;

impl ApplicationContextFactory {
    pub fn create(
        db: PgPool,
        market: Arc<dyn MarketClient>,
        audit: Option<Arc<dyn AuditSink>>,
    ) -> AppState {
        let portfolio = Arc::new(PgPortfolioRepository::new(db));
        let orders = Arc::new(OrderService::new(portfolio.clone(), market, audit));

        AppState { portfolio, orders }
    }
}
