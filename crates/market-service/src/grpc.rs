use std::sync::Arc;

use proto_lib::market::{
    market_service_server::MarketService as TonicMarketService, GetPriceRequest, GetPriceResponse,
};
use tonic::{Request, Response, Status};

use crate::service::market::{MarketService, MarketServiceError};

pub struct GrpcMarketService {
    market: Arc<MarketService>,
}

impl GrpcMarketService {
    pub fn new(market: Arc<MarketService>) -> Self {
        Self { market }
    }
}

#[tonic::async_trait]
impl TonicMarketService for GrpcMarketService {
    async fn get_price(
        &self,
        request: Request<GetPriceRequest>,
    ) -> Result<Response<GetPriceResponse>, Status> {
        let request = request.into_inner();
        let price = self
            .market
            .find_price(request.symbol)
            .await
            .map_err(market_error_to_status)?;

        Ok(Response::new(GetPriceResponse {
            symbol: price.symbol,
            price: price.price.to_string(),
        }))
    }
}

fn market_error_to_status(err: MarketServiceError) -> Status {
    match err {
        MarketServiceError::InvalidRequest(err) => Status::invalid_argument(err.to_string()),
        MarketServiceError::PriceNotFound(symbol) => {
            Status::not_found(format!("unknown symbol: {symbol}"))
        }
    }
}
