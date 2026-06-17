use anyhow::Context;
use market_service::{
    app::ApplicationContextFactory, app_with_state, GrpcMarketService, MarketServiceServer,
};
use std::net::SocketAddr;
use tonic::transport::Server;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let port = std::env::var("PORT").unwrap_or_else(|_| "3001".to_string());
    let grpc_port = std::env::var("GRPC_PORT").unwrap_or_else(|_| "50051".to_string());
    let addr: SocketAddr = format!("0.0.0.0:{port}")
        .parse()
        .context("parse market REST listen address")?;
    let grpc_addr: SocketAddr = format!("0.0.0.0:{grpc_port}")
        .parse()
        .context("parse market gRPC listen address")?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .context("bind market REST service")?;

    let state = ApplicationContextFactory::create();
    let grpc = GrpcMarketService::new(state.market.clone());

    println!("market-service listening on {addr}");
    println!("market-service gRPC listening on {grpc_addr}");

    let rest_server = async move {
        axum::serve(listener, app_with_state(state))
            .await
            .context("run market REST service")
    };
    let grpc_server = async move {
        Server::builder()
            .add_service(MarketServiceServer::new(grpc))
            .serve(grpc_addr)
            .await
            .context("run market gRPC service")
    };

    tokio::try_join!(rest_server, grpc_server)?;

    Ok(())
}
