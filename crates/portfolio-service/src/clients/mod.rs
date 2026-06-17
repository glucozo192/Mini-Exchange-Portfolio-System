use anyhow::Context;
use async_trait::async_trait;
use exchange_common::AuditEvent;
use proto_lib::market::{market_service_client::MarketServiceClient, GetPriceRequest};
use rust_decimal::Decimal;
use std::{str::FromStr, time::Duration};
use thiserror::Error;
use tokio::sync::Mutex;
use tonic::{transport::Channel, Code};

#[derive(Debug, Error)]
pub enum MarketClientError {
    #[error("invalid market request: {0}")]
    InvalidRequest(String),
    #[error("symbol not found")]
    NotFound,
    #[error("market service unavailable: {0}")]
    Unavailable(String),
}

#[async_trait]
pub trait MarketClient: Send + Sync {
    async fn get_price(&self, symbol: &str) -> Result<Decimal, MarketClientError>;
}

pub struct GrpcMarketClient {
    client: Mutex<MarketServiceClient<Channel>>,
    timeout: Duration,
}

impl GrpcMarketClient {
    pub async fn connect(endpoint: String) -> anyhow::Result<Self> {
        let client = MarketServiceClient::connect(endpoint.clone())
            .await
            .with_context(|| format!("connect to market gRPC endpoint {endpoint}"))?;

        Ok(Self {
            client: Mutex::new(client),
            timeout: Duration::from_secs(2),
        })
    }
}

#[async_trait]
impl MarketClient for GrpcMarketClient {
    async fn get_price(&self, symbol: &str) -> Result<Decimal, MarketClientError> {
        let request = GetPriceRequest {
            symbol: symbol.to_string(),
        };

        let call = async {
            let mut client = self.client.lock().await;
            client.get_price(request).await
        };

        let response = tokio::time::timeout(self.timeout, call)
            .await
            .map_err(|_| {
                MarketClientError::Unavailable("market gRPC request timed out".to_string())
            })?
            .map_err(map_tonic_status)?
            .into_inner();

        Decimal::from_str(&response.price).map_err(|err| {
            MarketClientError::Unavailable(format!(
                "market returned invalid decimal price for {}: {err}",
                response.symbol
            ))
        })
    }
}

fn map_tonic_status(status: tonic::Status) -> MarketClientError {
    match status.code() {
        Code::InvalidArgument => MarketClientError::InvalidRequest(status.message().to_string()),
        Code::NotFound => MarketClientError::NotFound,
        Code::Unavailable | Code::DeadlineExceeded | Code::Unknown => {
            MarketClientError::Unavailable(status.message().to_string())
        }
        _ => MarketClientError::Unavailable(format!(
            "market gRPC call failed with {}: {}",
            status.code(),
            status.message()
        )),
    }
}

#[derive(Debug, Error)]
pub enum AuditSinkError {
    #[error("audit service unavailable: {0}")]
    Unavailable(String),
}

#[async_trait]
pub trait AuditSink: Send + Sync {
    async fn publish(&self, event: AuditEvent) -> Result<(), AuditSinkError>;
}

pub struct HttpAuditSink {
    base_url: String,
    client: reqwest::Client,
}

impl HttpAuditSink {
    pub fn new(base_url: String) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl AuditSink for HttpAuditSink {
    async fn publish(&self, event: AuditEvent) -> Result<(), AuditSinkError> {
        let response = self
            .client
            .post(format!("{}/events", self.base_url))
            .json(&event)
            .send()
            .await
            .map_err(|err| {
                AuditSinkError::Unavailable(format!("POST {}/events: {err}", self.base_url))
            })?;

        if !response.status().is_success() {
            return Err(AuditSinkError::Unavailable(format!(
                "POST {} returned {}",
                response.url(),
                response.status()
            )));
        }

        Ok(())
    }
}
