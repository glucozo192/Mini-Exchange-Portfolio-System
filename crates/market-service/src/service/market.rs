use exchange_common::{Price, Symbol};
use std::sync::Arc;

use crate::{
    models::request::{PriceLookupRequest, PriceLookupRequestError},
    repository::market::MarketRepositoryTrait,
};

pub struct MarketService {
    repository: Arc<dyn MarketRepositoryTrait>,
}

impl MarketService {
    pub fn new(repository: Arc<dyn MarketRepositoryTrait>) -> Self {
        Self { repository }
    }

    pub async fn list_symbols(&self) -> Vec<Symbol> {
        self.repository.list_symbols().await
    }

    pub async fn list_prices(&self) -> Vec<Price> {
        self.repository.list_prices().await
    }

    pub async fn find_price(&self, symbol: String) -> Result<Price, MarketServiceError> {
        let request = PriceLookupRequest::new(symbol)?;

        self.repository
            .find_price(request.symbol())
            .await
            .ok_or_else(|| MarketServiceError::PriceNotFound(request.symbol().to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarketServiceError {
    InvalidRequest(PriceLookupRequestError),
    PriceNotFound(String),
}

impl From<PriceLookupRequestError> for MarketServiceError {
    fn from(value: PriceLookupRequestError) -> Self {
        Self::InvalidRequest(value)
    }
}

impl std::fmt::Display for MarketServiceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRequest(err) => write!(f, "{err}"),
            Self::PriceNotFound(symbol) => write!(f, "unknown symbol: {symbol}"),
        }
    }
}
