#![forbid(unsafe_code)]
mod startup;
use anyhow::{Context, Result};
use std::env;
use tokio::net::TcpListener;

async fn shutdown() {
    #[cfg(unix)]
    {
        if let Ok(mut term) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! { _=term.recv()=>{}, _=tokio::signal::ctrl_c()=>{} }
            return;
        }
    }
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "failed to listen for Ctrl-C");
    }
}

fn main() -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("start Tokio runtime")?;
    runtime.block_on(serve())
}

async fn serve() -> Result<()> {
    startup::load_dotenv()?;
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let (tokens, pan_key) = startup::keys()?;
    let db = startup::database().await?;
    let app = rust_card::router(
        db,
        startup::cache().await?,
        tokens,
        pan_key,
        startup::dev_profile(),
    )?;
    let port = env::var("APP_PORT")
        .unwrap_or_else(|_| "8080".into())
        .parse::<u16>()
        .context("APP_PORT must be a valid port")?;
    let listener = TcpListener::bind(("0.0.0.0", port))
        .await
        .context("bind HTTP listener")?;
    tracing::info!(address=%listener.local_addr()?,"listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}
