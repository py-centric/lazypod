// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Lazypod headless REST server entry point.
//!
//! Boots tokio, initializes non-ANSI structured logging, provisions or
//! loads the Argon2id API-token credential, assembles the layered router
//! and serves until Ctrl-C triggers a graceful drain.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::Parser;
use lazypod_core::engine::{EngineClient, LocalEngines};

use lazypod_server::auth::AuthVerifier;
use lazypod_server::config::{ConfigOverrides, ServerConfig};
use lazypod_server::routes::build_router;
use lazypod_server::state::AppState;

/// Command-line surface; every flag overrides its environment variable.
#[derive(Debug, Parser)]
#[command(
    name = "lazypod-server",
    about = "Headless REST server exposing Lazypod container operations",
    version
)]
struct Cli {
    /// Listen address; beats `LAZYPOD_LISTEN_ADDR`.
    #[arg(long)]
    listen: Option<String>,

    /// Token hash file path; beats `LAZYPOD_API_TOKEN_FILE`.
    #[arg(long = "token-file")]
    token_file: Option<PathBuf>,
}

fn main() -> Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("building the tokio runtime")?;
    runtime.block_on(async_main())
}

async fn async_main() -> Result<()> {
    let cli = Cli::parse();

    let config = ServerConfig::from_env(ConfigOverrides {
        listen_addr: cli.listen,
        token_file: cli.token_file,
    });

    initialize_tracing();

    let auth = AuthVerifier::load_or_initialize(&config.token_file)
        .context("provisioning the API token credential")?;

    let client: Arc<dyn EngineClient> = Arc::new(LocalEngines);
    let state = AppState::new(client, config.engines.clone(), auth);
    let app = build_router(state);

    let listener = tokio::net::TcpListener::bind(&config.listen_addr)
        .await
        .with_context(|| format!("binding {}", config.listen_addr))?;

    tracing::info!(
        addr = %config.listen_addr,
        engines = ?config.engines,
        actions_enabled = cfg!(feature = "actions"),
        "lazypod-server listening"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server accept loop")?;

    tracing::info!("graceful shutdown complete");
    Ok(())
}

fn initialize_tracing() {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        // Structured output for journald/container log collectors.
        .with_ansi(false)
        .init();
}

/// Resolves when Ctrl-C arrives so hyper can finish in-flight requests.
async fn shutdown_signal() {
    match tokio::signal::ctrl_c().await {
        Ok(()) => tracing::info!("ctrl-c received; draining in-flight requests"),
        Err(err) => tracing::error!(error.chain = %err, "failed to listen for shutdown signal"),
    }
}
