// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! `/metrics` scrape contract: the request-duration histogram family must
//! appear after live traffic so the p95/p99 SLOs stay measurable.

mod common;

use axum::http::StatusCode;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use common::{app, get};

/// Spawn the loopback metrics listener on an ephemeral port and return its
/// socket address.
async fn metrics_listener() -> std::net::SocketAddr {
    // Install the global recorder BEFORE any traffic so histogram
    // observations never land in the no-op recorder window.
    lazypod_server::metrics::init();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral metrics port");
    let addr = listener.local_addr().expect("local addr");
    tokio::spawn(lazypod_server::metrics::serve(listener));
    addr
}

async fn scrape(addr: std::net::SocketAddr) -> String {
    let mut stream = tokio::net::TcpStream::connect(addr)
        .await
        .expect("connect metrics listener");
    stream
        .write_all(b"GET /metrics HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n")
        .await
        .expect("write scrape request");
    let mut raw = String::new();
    stream.read_to_string(&mut raw).await.expect("read scrape");
    raw
}

#[tokio::test]
async fn duration_histogram_family_present_in_scrape_after_request() {
    let metrics_addr = metrics_listener().await;

    // One real request through the layered router drives the histogram
    // middleware end to end; the response completes only after recording.
    let router = app();
    let (status, _) = get(&router, "/healthz").await;
    assert_eq!(status, StatusCode::OK);

    let raw = scrape(metrics_addr).await;
    assert!(
        raw.contains(lazypod_server::metrics::HTTP_REQUEST_DURATION_SECONDS),
        "duration histogram family missing from /metrics output: {raw}"
    );
}

#[tokio::test]
async fn duration_histogram_carries_matched_route_template_label() {
    let metrics_addr = metrics_listener().await;

    let router = app();
    let (status, _) = get(&router, "/healthz").await;
    assert_eq!(status, StatusCode::OK);

    let raw = scrape(metrics_addr).await;
    assert!(
        raw.contains("route=\"/healthz\""),
        "matched route template label missing from /metrics output: {raw}"
    );
}
