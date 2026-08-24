// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Loopback Prometheus metrics listener.
//!
//! An external Prometheus instance (already deployed) scrapes this
//! endpoint; it is intentionally unauthenticated and bound to loopback
//! only. Metric families follow the alert rules shipped in
//! `deploy/prometheus/alerts.yml`.

/// Default metrics bind address.
pub const DEFAULT_METRICS_ADDR: &str = "127.0.0.1:9108";

/// Environment variable overriding the metrics bind address.
pub const ENV_METRICS_ADDR: &str = "LAZYPOD_METRICS_ADDR";

/// Counters shared with the request path and audit writer.
#[derive(Debug, Default)]
pub struct Metrics {
    /// Auth failures by reason class.
    pub auth_failures_total: u64,
}

/// Resolve the metrics listener address from the environment.
#[must_use]
pub fn metrics_addr() -> String {
    std::env::var(ENV_METRICS_ADDR)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_METRICS_ADDR.to_owned())
}

/// Serve `/metrics` until the task is cancelled.
///
/// # Panics
/// Panics only if the recorder was never installed, which cannot happen:
/// the `OnceLock` initializer runs on first call before any request.
pub async fn serve(listener: tokio::net::TcpListener) {
    use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    static HANDLE: std::sync::OnceLock<PrometheusHandle> = std::sync::OnceLock::new();
    let handle = HANDLE.get_or_init(|| {
        PrometheusBuilder::new()
            .install_recorder()
            .expect("metrics recorder installs exactly once")
    });

    loop {
        let Ok((mut socket, _)) = listener.accept().await else {
            break;
        };
        let render: &'static PrometheusHandle = handle;
        tokio::spawn(async move {
            let mut buf = [0_u8; 4096];
            let read = socket.read(&mut buf).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..read]);
            let body = if request.starts_with("GET /metrics") {
                format!("{}\n", render.render())
            } else {
                "not found\n".to_owned()
            };
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: text/plain; version=0.0.4\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
        });
    }
}

/// Record one authentication failure under `reason`.
pub fn record_auth_failure(reason: &str) {
    metrics::counter!("lazypod_auth_failures_total", "reason" => reason.to_owned()).increment(1);
}
