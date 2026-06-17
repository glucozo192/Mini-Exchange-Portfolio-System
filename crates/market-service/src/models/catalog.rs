use exchange_common::{Price, Symbol};
use std::collections::HashMap;

#[derive(Clone)]
pub struct MarketCatalog {
    symbols: Vec<Symbol>,
    prices: HashMap<String, Price>,
}

impl MarketCatalog {
    pub fn new(symbols: Vec<Symbol>, prices: Vec<Price>) -> Self {
        let prices = prices
            .into_iter()
            .map(|price| (price.symbol.to_uppercase(), price))
            .collect();

        Self { symbols, prices }
    }

    pub fn symbols(&self) -> Vec<Symbol> {
        self.symbols.clone()
    }

    pub fn prices(&self) -> Vec<Price> {
        let mut prices = self.prices.values().cloned().collect::<Vec<_>>();
        prices.sort_by(|left, right| left.symbol.cmp(&right.symbol));
        prices
    }

    pub fn price(&self, symbol: &str) -> Option<Price> {
        self.prices.get(&symbol.to_uppercase()).cloned()
    }
}
