use anyhow::Context;
use portfolio_service::{app, run_migrations, GrpcMarketClient, HttpAuditSink};
use sqlx::postgres::PgPoolOptions;
use std::{net::SocketAddr, sync::Arc};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://exchange:exchange@localhost:5432/exchange".to_string());
    let market_grpc_url = std::env::var("MARKET_GRPC_URL")
        .unwrap_or_else(|_| "http://market-service:50051".to_string());
    let audit_url = std::env::var("AUDIT_SERVICE_URL").ok();
    let port = std::env::var("PORT").unwrap_or_else(|_| "3002".to_string());
    let addr: SocketAddr = format!("0.0.0.0:{port}")
        .parse()
        .context("parse portfolio listen address")?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;
    run_migrations(&db).await?;

    let market = Arc::new(GrpcMarketClient::connect(market_grpc_url).await?);
    let audit = audit_url
        .map(|url| Arc::new(HttpAuditSink::new(url)) as Arc<dyn portfolio_service::AuditSink>);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .context("bind portfolio service")?;

    println!("portfolio-service listening on {addr}");
    axum::serve(listener, app(db, market, audit))
        .await
        .context("run portfolio service")?;

    Ok(())
}
