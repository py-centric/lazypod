// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Authentication throttling and lockout integration coverage.

mod common;

use axum::http::{header, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use common::TEST_TOKEN;

async fn send_from(
    router: &axum::Router,
    token: &str,
    peer: &str,
) -> (StatusCode, serde_json::Value) {
    let addr: std::net::SocketAddr = format!("{peer}:40000").parse().expect("peer addr");
    let request = axum::http::Request::builder()
        .uri("/api/v1/snapshot")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .extension(axum::extract::ConnectInfo(addr))
        .body(axum::body::Body::empty())
        .expect("static request parts");
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("in-memory router serves");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let body = if bytes.is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_slice(&bytes).unwrap_or(serde_json::json!({}))
    };
    (status, body)
}

#[tokio::test]
async fn repeated_failures_lock_the_peer_even_for_valid_tokens() {
    let router = common::app();

    for _ in 0..5 {
        let (status, _) = send_from(&router, "wrong-token", "10.1.0.1").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    // The peer is now locked: a CORRECT credential is rejected without
    // running Argon2id, with the distinct `locked` code.
    let (status, body) = send_from(&router, TEST_TOKEN, "10.1.0.1").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "locked", "envelope: {body}");
}

#[tokio::test]
async fn success_keeps_the_peer_open() {
    let router = common::app();

    let (status, _) = send_from(&router, "wrong-token", "10.1.0.2").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = send_from(&router, TEST_TOKEN, "10.1.0.2").await;
    assert_eq!(
        status,
        StatusCode::OK,
        "valid auth must reset failures: {body}"
    );

    // Still open after another isolated failure.
    let (status, _) = send_from(&router, "wrong-token", "10.1.0.2").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = send_from(&router, TEST_TOKEN, "10.1.0.2").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn peers_are_isolated() {
    let router = common::app();

    for _ in 0..5 {
        let (status, _) = send_from(&router, "wrong-token", "10.1.0.3").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    // 10.1.0.3 is locked...
    let (status, _) = send_from(&router, TEST_TOKEN, "10.1.0.3").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // ...but a different peer is unaffected.
    let (status, _) = send_from(&router, TEST_TOKEN, "10.1.0.4").await;
    assert_eq!(status, StatusCode::OK);
}
