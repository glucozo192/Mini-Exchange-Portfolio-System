use exchange_common::{Price, Symbol};
use rust_decimal::Decimal;

pub fn symbols() -> Vec<Symbol> {
    vec![
        Symbol {
            symbol: "BTC".to_string(),
            name: "Bitcoin".to_string(),
        },
        Symbol {
            symbol: "ETH".to_string(),
            name: "Ethereum".to_string(),
        },
        Symbol {
            symbol: "SOL".to_string(),
            name: "Solana".to_string(),
        },
    ]
}

pub fn prices() -> Vec<Price> {
    vec![
        Price {
            symbol: "BTC".to_string(),
            price: Decimal::new(6500000, 2),
        },
        Price {
            symbol: "ETH".to_string(),
            price: Decimal::new(320000, 2),
        },
        Price {
            symbol: "SOL".to_string(),
            price: Decimal::new(15000, 2),
        },
    ]
}
