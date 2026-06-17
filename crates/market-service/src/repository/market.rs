use async_trait::async_trait;
use exchange_common::{Price, Symbol};

use crate::{fixtures, models::catalog::MarketCatalog};

#[async_trait]
pub trait MarketRepositoryTrait: Send + Sync {
    async fn list_symbols(&self) -> Vec<Symbol>;
    async fn list_prices(&self) -> Vec<Price>;
    async fn find_price(&self, symbol: &str) -> Option<Price>;
}

#[derive(Clone)]
pub struct InMemoryMarketRepository {
    catalog: MarketCatalog,
}

impl InMemoryMarketRepository {
    pub fn from_fixtures() -> Self {
        Self {
            catalog: MarketCatalog::new(fixtures::symbols(), fixtures::prices()),
        }
    }
}

impl Default for InMemoryMarketRepository {
    fn default() -> Self {
        Self::from_fixtures()
    }
}

#[async_trait]
impl MarketRepositoryTrait for InMemoryMarketRepository {
    async fn list_symbols(&self) -> Vec<Symbol> {
        self.catalog.symbols()
    }

    async fn list_prices(&self) -> Vec<Price> {
        self.catalog.prices()
    }

    async fn find_price(&self, symbol: &str) -> Option<Price> {
        self.catalog.price(symbol)
    }
}
