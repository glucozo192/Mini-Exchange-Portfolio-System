use std::sync::Arc;

use crate::{repository::market::InMemoryMarketRepository, service::market::MarketService};

#[derive(Clone)]
pub struct AppState {
    pub market: Arc<MarketService>,
}

pub struct ApplicationContextFactory;

impl ApplicationContextFactory {
    pub fn create() -> AppState {
        let repository = Arc::new(InMemoryMarketRepository::from_fixtures());
        let market = Arc::new(MarketService::new(repository));

        AppState { market }
    }
}
