// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Lazypod headless REST server entry point.
//!
//! Boots tokio, initializes non-ANSI structured logging, opens the
//! hash-chained JSONL audit ledger (with a startup self-test), provisions
//! or loads the Argon2id API-token credential, assembles the layered
//! router plus a loopback metrics listener and serves until Ctrl-C or
//! SIGTERM triggers a graceful drain.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use axum::Router;
use clap::{Parser, Subcommand};
use lazypod_core::engine::{EngineClient, LocalEngines};
use tokio_rustls::TlsAcceptor;

use lazypod_server::audit::chain;
use lazypod_server::audit::config::AuditConfig;
use lazypod_server::audit::sink::{FsyncPolicy, JsonlPolicy, JsonlSink};
use lazypod_server::audit::types::{AuditEvent, AuditRecord};
use lazypod_server::audit::writer::FailSafeSink;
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

    #[command(subcommand)]
    command: Option<Command>,
}

/// Offline maintenance subcommands.
#[derive(Debug, Subcommand)]
enum Command {
    /// Verify the SHA-256 hash chain of an audit ledger file.
    AuditVerify {
        /// Path to the audit JSONL ledger (or a rotation sibling).
        #[arg(long)]
        file: PathBuf,

        /// Emit a machine-readable report.
        #[arg(long)]
        json: bool,
    },
    /// Rotate the API credential and print the fresh pairing QR.
    PairingQr {
        /// Token hash file path; beats `LAZYPOD_API_TOKEN_FILE`.
        #[arg(long = "token-file")]
        token_file: Option<PathBuf>,

        /// Address encoded into the QR; beats `LAZYPOD_PAIRING_BASE_URL`.
        #[arg(long)]
        base_url: Option<String>,
    },
    /// Serve HTTP traffic (default when no subcommand is given).
    Serve {
        /// Listen address; beats `LAZYPOD_LISTEN_ADDR`.
        #[arg(long)]
        listen: Option<String>,

        /// Token hash file path; beats `LAZYPOD_API_TOKEN_FILE`.
        #[arg(long = "token-file")]
        token_file: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if let Some(Command::AuditVerify { file, json }) = &cli.command {
        return run_audit_verify(file, *json);
    }

    if let Some(Command::PairingQr {
        token_file,
        base_url,
    }) = &cli.command
    {
        return run_pairing_qr(token_file.clone(), base_url.clone());
    }

    let (listen, token_file) = match &cli.command {
        Some(Command::Serve { listen, token_file }) => (listen.clone(), token_file.clone()),
        _ => (cli.listen.clone(), cli.token_file.clone()),
    };

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("building the tokio runtime")?;
    runtime.block_on(async_main(listen, token_file))
}

/// Rotate-then-display: mints a fresh credential (hash-only persistence),
/// prints it once with its QR symbol, and notes re-pairing requirements.
///
/// # Errors
/// Propagates provisioning or rendering failures.
fn run_pairing_qr(token_file: Option<PathBuf>, base_url_override: Option<String>) -> Result<()> {
    use std::io::Write as _;

    let overrides = ConfigOverrides {
        listen_addr: None,
        token_file,
    };
    let config = ServerConfig::from_env(overrides);
    let (_verifier, token) = AuthVerifier::load_or_initialize_with_token(&config.token_file)?;
    let token = token.context("existing credential rotated; new code printed")?;

    let effective_url = base_url_override.unwrap_or_else(|| config.pairing_base_url.clone());
    let payload = lazypod_server::pairing::build_pairing_payload(&effective_url, &token)
        .context("building the pairing payload")?;

    let mut out = std::io::stdout().lock();
    lazypod_server::pairing::print_pairing_display(
        &mut out,
        &payload,
        &token,
        std::env::var("COLUMNS")
            .ok()
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(80),
    )?;
    out.flush().context("flushing the pairing display")?;
    // Interactive operator note; stderr keeps stdout clean for scanners.
    let _ = writeln!(
        std::io::stderr(),
        "Note: previously enrolled devices must re-pair with this new code."
    );
    Ok(())
}

/// Offline verifier: streams the ledger through the chain checker and
/// exits nonzero on any integrity violation.
#[allow(clippy::print_stdout)] // the verifier is a CLI tool; stdout IS its interface
fn run_audit_verify(file: &std::path::Path, json: bool) -> Result<()> {
    let display = file.display().to_string();
    let handle =
        std::fs::File::open(file).with_context(|| format!("opening audit ledger {display}"))?;
    let reader = std::io::BufReader::new(handle);
    let report = chain::verify_chain(reader)
        .map_err(|e| anyhow::anyhow!("reading {}: {e}", file.display()))?;
    let valid = report.gaps.is_empty() && report.hash_mismatches.is_empty();

    if json {
        println!(
            "{}",
            serde_json::json!({
                "file": file.display().to_string(),
                "records": report.records,
                "first_seq": report.first_seq,
                "last_seq": report.last_seq,
                "gaps": report.gaps,
                "hash_mismatches": report.hash_mismatches,
                "valid": valid,
            })
        );
    } else {
        println!("ledger : {}", file.display());
        println!("records: {}", report.records);
        println!("seq    : {:?}..{:?}", report.first_seq, report.last_seq);
        println!("gaps   : {:?}", report.gaps);
        println!("mismatched hashes: {:?}", report.hash_mismatches);
        println!("result : {}", if valid { "OK" } else { "CORRUPT" });
    }

    if valid {
        Ok(())
    } else {
        std::process::exit(1);
    }
}

/// Open the JSONL ledger, wrap it in the fail-safe sink, run the startup
/// self-test, and return the spawned writer handle.
async fn bootstrap_audit() -> Result<lazypod_server::audit::writer::AuditHandle> {
    // Audit pipeline: harden paths, open the ledger, wrap in FailSafe.
    let audit_cfg = AuditConfig::from_env();
    std::fs::create_dir_all(&audit_cfg.dir)
        .with_context(|| format!("creating audit dir {}", audit_cfg.dir.display()))?;
    audit_cfg
        .validate_hardening()
        .context("audit path hardening check failed")?;
    let ledger_path = audit_cfg.dir.join("audit.jsonl");
    let policy = JsonlPolicy {
        fsync: FsyncPolicy::EveryN(audit_cfg.fsync_batch.max(1)),
        ..JsonlPolicy::testing()
    };
    let primary: Arc<dyn lazypod_server::audit::sink::AuditSink> =
        Arc::new(JsonlSink::open(ledger_path, policy).context("opening the audit ledger")?);
    let failsafe = Arc::new(FailSafeSink::new(
        primary,
        audit_cfg.dir.join("fallback.jsonl"),
        JsonlPolicy::testing(),
    )?);
    let handle = lazypod_server::audit::writer::AuditHandle::spawn(failsafe);

    // Startup self-test: one record must round-trip and verify.
    let selftest = AuditRecord::system_event(
        "success",
        AuditEvent::Lifecycle {
            phase: "selftest".to_owned(),
            detail: Some("startup".to_owned()),
        },
    );
    handle
        .emit_mandatory(selftest)
        .await
        .context("audit startup self-test write failed")?;
    handle.flush().await;
    if audit_cfg.explicitly_configured {
        let tail = handle.tail_hash().unwrap_or_default();
        tracing::info!(tail_hash = %tail, "audit ledger self-test complete");
    }
    Ok(handle)
}

async fn async_main(listen: Option<String>, token_file: Option<PathBuf>) -> Result<()> {
    let cli_overrides = ConfigOverrides {
        listen_addr: listen,
        token_file,
    };

    let config = ServerConfig::from_env(cli_overrides);
    initialize_tracing();
    // Eager recorder install: no observation is lost to a no-op window.
    lazypod_server::metrics::init();

    let audit_handle = bootstrap_audit().await?;

    let (auth, fresh_token) = AuthVerifier::load_or_initialize_with_token(&config.token_file)
        .context("provisioning the API token credential")?;

    let client: Arc<dyn EngineClient> = Arc::new(LocalEngines);
    let state = AppState::new_with_audit(client, config.engines.clone(), auth, audit_handle);

    // Configuration finished resolving: the readiness probe may admit it.
    state.mark_config_loaded();

    let config_hash = sha256_hex(format!("{config:?}").as_bytes());
    state.audit().emit_best_effort(AuditRecord::system_event(
        "success",
        AuditEvent::ConfigLoaded {
            config_hash: config_hash.clone(),
        },
    ));

    // First boot: surface the pairing QR on the interactive terminal
    // (FR-001). Payload address uses the configured pairing base URL.
    display_pairing_on_first_boot(&config, fresh_token.as_deref())?;

    let app = build_router(state.clone());

    // ADR-0004 event stream: poll snapshots on a fixed cadence and fan out
    // canonical payloads whenever they change. Dropping the handle detaches
    // the loop; it exits on its own when the shutdown watch flips below.
    let (refresh_shutdown_tx, refresh_shutdown_rx) = tokio::sync::watch::channel(false);
    drop(lazypod_server::routes::ws::spawn_refresh_loop(
        state.clone(),
        lazypod_server::routes::ws::refresh_interval_from_env(),
        refresh_shutdown_rx,
    ));
    tokio::spawn(async move {
        shutdown_signal().await;
        let _ = refresh_shutdown_tx.send(true);
    });

    // Optional in-process TLS termination: opt-in via LAZYPOD_TLS_CERT +
    // LAZYPOD_TLS_KEY (see ADR-0010). Half-configured env fails startup;
    // unset means the plain loopback HTTP default is unchanged.
    let tls_acceptor =
        match lazypod_server::tls::TlsConfig::from_env().context("resolving TLS configuration")? {
            Some(tls) => {
                let acceptor = tls
                    .build_acceptor()
                    .context("loading TLS certificate and key")?;
                tracing::info!(
                    cert = %tls.cert_path().display(),
                    key = %tls.key_path().display(),
                    "TLS termination enabled on the API listener"
                );
                Some(acceptor)
            }
            None => None,
        };

    let listener = tokio::net::TcpListener::bind(&config.listen_addr)
        .await
        .with_context(|| format!("binding {}", config.listen_addr))?;

    // Metrics on a separate unauthenticated LOOPBACK listener. This
    // listener stays plain HTTP regardless of TLS opt-in: it must never be
    // exposed beyond loopback (see ADR-0010).
    let metrics_addr = lazypod_server::metrics::metrics_addr();
    let metrics_listener = tokio::net::TcpListener::bind(&metrics_addr)
        .await
        .with_context(|| format!("binding metrics listener {metrics_addr}"))?;
    tokio::spawn(lazypod_server::metrics::serve(metrics_listener));

    tracing::info!(
        addr = %config.listen_addr,
        metrics = %metrics_addr,
        engines = ?config.engines,
        actions_enabled = cfg!(feature = "actions"),
        tls = tls_acceptor.is_some(),
        "lazypod-server listening"
    );

    state.audit().emit_best_effort(AuditRecord::system_event(
        "success",
        AuditEvent::ServerStart {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            actions_feature: cfg!(feature = "actions"),
            config_hash: config_hash.clone(),
            listen_addr: config.listen_addr.clone(),
        },
    ));

    if let Some(acceptor) = tls_acceptor {
        serve_https(listener, app, acceptor)
            .await
            .context("TLS server accept loop")?;
    } else {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server accept loop")?;
    }

    let final_hash = state.audit().tail_hash().unwrap_or_default();
    state.audit().emit_best_effort(AuditRecord::system_event(
        "success",
        AuditEvent::Lifecycle {
            phase: "shutdown".to_owned(),
            detail: Some(final_hash),
        },
    ));
    state.audit().flush().await;
    tracing::info!("graceful shutdown complete");
    Ok(())
}

/// Accept loop for the opt-in TLS listener: each TCP stream is upgraded to
/// TLS by rustls, then served over HTTP/1.1 by hyper. Shutdown stops
/// accepting, signals every live connection to finish its in-flight
/// request gracefully, and waits for them before returning.
async fn serve_https(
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
fn display_pairing_on_first_boot(config: &ServerConfig, fresh_token: Option<&str>) -> Result<()> {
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

fn initialize_tracing() {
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
async fn shutdown_signal() {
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

fn sha256_hex(data: &[u8]) -> String {
    use sha2::Digest as _;
    use std::fmt::Write as _;
    let digest = sha2::Sha256::digest(data);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(out, "{byte:02x}");
    }
    out
}
