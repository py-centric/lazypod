// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

use anyhow::{Context, Result};
use axum::Router;
use lazypod_server::config::ServerConfig;
use tokio_rustls::TlsAcceptor;

/// Accept loop for the opt-in TLS listener: each TCP stream is upgraded to
/// TLS by rustls, then served over HTTP/1.1 by hyper. Shutdown stops
/// accepting, signals every live connection to finish its in-flight
/// request gracefully, and waits for them before returning.
pub(crate) async fn serve_https(
    listener: tokio::net::TcpListener,
    app: Router,
    acceptor: TlsAcceptor,
) -> Result<()> {
    use hyper_util::rt::TokioIo;
    use hyper_util::service::TowerToHyperService;

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let mut connections = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            () = shutdown_signal() => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, peer)) => {
                    let app = app.clone();
                    let acceptor = acceptor.clone();
                    let mut shutdown_rx = shutdown_rx.clone();
                    connections.spawn(async move {
                        match acceptor.accept(stream).await {
                            Ok(tls_stream) => {
                                let service = TowerToHyperService::new(app);
                                let conn = hyper::server::conn::http1::Builder::new()
                                    .serve_connection(TokioIo::new(tls_stream), service);
                                tokio::pin!(conn);
                                loop {
                                    tokio::select! {
                                        outcome = &mut conn => {
                                            if let Err(err) = outcome {
                                                tracing::debug!(
                                                    %peer,
                                                    error = %err,
                                                    "TLS connection ended with error"
                                                );
                                            }
                                            break;
                                        }
                                        _ = shutdown_rx.changed() => {
                                            conn.as_mut().graceful_shutdown();
                                        }
                                    }
                                }
                            }
                            Err(err) => {
                                // Handshake failures are usually probes or
                                // hostile clients: warn once per event.
                                tracing::warn!(%peer, error = %err, "TLS handshake failed");
                            }
                        }
                    });
                }
                Err(err) => tracing::warn!(error = %err, "accepting on TLS listener failed"),
            },
        }
    }

    // Graceful drain: tell every live connection to finish its in-flight
    // request, then wait for all tasks to complete.
    shutdown_tx.send_replace(true);
    while connections.join_next().await.is_some() {}
    Ok(())
}

/// First boot: surface the pairing QR on the interactive terminal (FR-001).
/// Payload address uses the configured pairing base URL.
///
/// # Errors
/// Propagates stdout write failures.
pub(crate) fn display_pairing_on_first_boot(
    config: &ServerConfig,
    fresh_token: Option<&str>,
) -> Result<()> {
    use std::io::Write as _;

    let Some(token) = fresh_token else {
        return Ok(());
    };
    let cols = std::env::var("COLUMNS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(80);
    let payload = lazypod_server::pairing::build_pairing_payload(&config.pairing_base_url, token)
        .context("building the pairing payload")?;
    let mut out = std::io::stdout().lock();
    lazypod_server::pairing::print_pairing_display(&mut out, &payload, token, cols)?;
    out.flush().context("flushing the pairing display")
}

pub(crate) fn initialize_tracing() {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        // Structured output for journald/container log collectors.
        .with_ansi(false)
        .init();
}

/// Resolves when Ctrl-C or SIGTERM arrives so hyper can finish in-flight
/// requests. Both signals trigger the same graceful drain; on platforms
/// without POSIX signals only Ctrl-C participates.
pub(crate) async fn shutdown_signal() {
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
                Some(())
            }
            Err(err) => {
                tracing::error!(
                    error.chain = %err,
                    "failed to install SIGTERM handler"
                );
                None
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<Option<()>>();

    tokio::select! {
        outcome = tokio::signal::ctrl_c() => match outcome {
            Ok(()) => tracing::info!("ctrl-c received; draining in-flight requests"),
            Err(err) => tracing::error!(error.chain = %err, "failed to listen for shutdown signal"),
        },
        drained = terminate => {
            if drained.is_some() {
                tracing::info!("SIGTERM received; draining in-flight requests");
            }
        }
    }
}

pub(crate) fn sha256_hex(data: &[u8]) -> String {
    use sha2::Digest as _;
    use std::fmt::Write as _;
    let digest = sha2::Sha256::digest(data);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(out, "{byte:02x}");
    }
    out
}
