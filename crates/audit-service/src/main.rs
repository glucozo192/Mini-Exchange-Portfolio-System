use anyhow::Context;
use audit_service::app;
use std::net::SocketAddr;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let port = std::env::var("PORT").unwrap_or_else(|_| "3003".to_string());
    let addr: SocketAddr = format!("0.0.0.0:{port}")
        .parse()
        .context("parse audit listen address")?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .context("bind audit service")?;

    println!("audit-service listening on {addr}");
    axum::serve(listener, app())
        .await
        .context("run audit service")?;

    Ok(())
}
