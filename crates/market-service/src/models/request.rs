#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceLookupRequest {
    symbol: String,
}

impl PriceLookupRequest {
    pub fn new(symbol: String) -> Result<Self, PriceLookupRequestError> {
        let symbol = symbol.trim().to_uppercase();

        if symbol.is_empty() {
            return Err(PriceLookupRequestError::EmptySymbol);
        }

        if !symbol
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            return Err(PriceLookupRequestError::InvalidSymbol(symbol));
        }

        Ok(Self { symbol })
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriceLookupRequestError {
    EmptySymbol,
    InvalidSymbol(String),
}

impl std::fmt::Display for PriceLookupRequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptySymbol => write!(f, "symbol is required"),
            Self::InvalidSymbol(symbol) => write!(f, "invalid symbol: {symbol}"),
        }
    }
}
