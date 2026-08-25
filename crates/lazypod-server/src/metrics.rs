// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Loopback Prometheus metrics listener.
//!
//! An external Prometheus instance (already deployed) scrapes this
//! endpoint; it is intentionally unauthenticated and bound to loopback
//! only. Metric families follow the alert rules shipped in
//! `deploy/prometheus/alerts.yml`:
//!
//! - `lazypod_auth_failures_total` (counter): auth failures by reason class
//! - `http_request_duration_seconds` (histogram): request wall latency per
//!   `route` template, `method` and response `status`. This family makes
//!   the documented API SLOs measurable: p95 < 200 ms and p99 < 500 ms.

use axum::extract::{MatchedPath, Request};
use axum::middleware::Next;
use axum::response::Response;
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};

/// Default metrics bind address.
pub const DEFAULT_METRICS_ADDR: &str = "127.0.0.1:9108";

/// Environment variable overriding the metrics bind address.
pub const ENV_METRICS_ADDR: &str = "LAZYPOD_METRICS_ADDR";

/// Name of the request-latency histogram family exported on `/metrics`.
pub const HTTP_REQUEST_DURATION_SECONDS: &str = "http_request_duration_seconds";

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

static HANDLE: std::sync::OnceLock<PrometheusHandle> = std::sync::OnceLock::new();

fn render_handle() -> &'static PrometheusHandle {
    HANDLE.get_or_init(|| {
        PrometheusBuilder::new()
            .install_recorder()
            .expect("metrics recorder installs exactly once")
    })
}

/// Install the global Prometheus recorder eagerly.
///
/// Call before serving any traffic so latency observations made prior to
/// the metrics accept-loop starting are captured instead of hitting the
/// no-op recorder. Idempotent.
pub fn init() {
    let _ = render_handle();
}

/// Serve `/metrics` until the task is cancelled.
///
/// # Panics
/// Panics only if the recorder was never installed, which cannot happen:
/// the `OnceLock` initializer runs on first call before any request.
pub async fn serve(listener: tokio::net::TcpListener) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let render: &'static PrometheusHandle = render_handle();

    loop {
        let Ok((mut socket, _)) = listener.accept().await else {
            break;
        };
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

/// Middleware: measure inner-call wall latency and record it into the
/// [`HTTP_REQUEST_DURATION_SECONDS`] histogram.
///
/// The `route` label carries the MATCHED route template via `MatchedPath`
/// (for example `/api/v1/containers/{id}`), keeping label cardinality
/// bounded; requests that match no route record `unmatched`. Wires in just
/// inside the request-id propagation layer so measured time covers the
/// full auth/tracing/handler stack.
///
/// # Errors
/// Never fails; all outcomes produce a response.
pub async fn track_request_duration(req: Request, next: Next) -> Response {
    let started = std::time::Instant::now();
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
        .to_owned();
    let method = req.method().as_str().to_owned();

    let response = next.run(req).await;

    let seconds = started.elapsed().as_secs_f64();
    metrics::histogram!(
        HTTP_REQUEST_DURATION_SECONDS,
        "route" => route,
        "method" => method,
        "status" => response.status().as_u16().to_string(),
    )
    .record(seconds);
    response
}
