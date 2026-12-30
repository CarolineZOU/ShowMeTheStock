use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let port = wb_config::port();
    tracing::info!("starting ShowMeTheStock API on 127.0.0.1:{port}");
    wb_api::serve(port).await?;
    Ok(())
}
