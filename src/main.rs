use mdcp::server::Server;
use mdcp::worker;
use rmcp::ServiceExt;
use rmcp::transport::stdio;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    tracing::info!("Starting MCP server");

    let (tx, rx) = tokio::sync::mpsc::channel(32);
    tokio::spawn(worker::run_worker(rx));

    let server = Server::new(tx);
    let service = server.serve(stdio()).await?;
    service.waiting().await?;

    Ok(())
}
