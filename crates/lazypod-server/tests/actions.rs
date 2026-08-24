// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Mutation-endpoint coverage; compiled only with `--features actions`.
//!
//! Asserts the auth matrix (401 without token, 200 with token) and strict
//! segment validation for kind and action.

#![cfg(feature = "actions")]

mod common;

use axum::http::{header, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;
use uuid::Uuid;

use common::{app, get, post_anonymous, post_authed, post_authed_with_key, TEST_TOKEN};

/// Drain a response body into parsed JSON.
async fn body_json(response: axum::response::Response) -> serde_json::Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
}

#[tokio::test]
async fn version_advertises_actions_capability() {
    let (status, body) = get(&app(), "/version").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["capabilities"],
        serde_json::json!(["actions"]),
        "actions feature must be advertised"
    );
}

#[tokio::test]
async fn action_without_token_is_401_not_404() {
    let (status, body) =
        post_anonymous(&app(), "/api/v1/container/1/actions/stop?engine=mock").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "unauthorized");
}

#[tokio::test]
async fn action_without_idempotency_key_is_400() {
    // Bypass the key-stamping helper: the raw request must be refused.
    let router = app();
    let request = axum::http::Request::builder()
        .method("POST")
        .uri("/api/v1/container/1/actions/stop?engine=mock")
        .header(header::AUTHORIZATION, format!("Bearer {}", TEST_TOKEN))
        .body(axum::body::Body::empty())
        .expect("request");
    let response = router.oneshot(request).await.expect("call");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = body_json(response).await;
    assert_eq!(body["code"], "missing_idempotency_key", "{body}");
    assert_eq!(body["status"], 400);
    assert_eq!(body["type"], "about:blank");
}

#[tokio::test]
async fn action_with_malformed_idempotency_key_is_400() {
    let (status, body) = post_authed_with_key(
        &app(),
        "/api/v1/container/1/actions/stop?engine=mock",
        "not-a-uuid",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "missing_idempotency_key", "{body}");
}

#[tokio::test]
async fn replaying_an_admitted_idempotency_key_is_conflict() {
    let router = app();
    let key = Uuid::now_v7().to_string();
    let uri = "/api/v1/container/1/actions/stop?engine=mock";

    let (first_status, first_body) = post_authed_with_key(&router, uri, &key).await;
    assert_eq!(first_status, StatusCode::OK, "{first_body}");

    let (replay_status, replay_body) = post_authed_with_key(&router, uri, &key).await;
    assert_eq!(replay_status, StatusCode::CONFLICT, "{replay_body}");
    assert_eq!(replay_body["code"], "idempotency_conflict");
    assert_eq!(replay_body["status"], 409);
    assert!(
        replay_body["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains(&key)),
        "conflict detail names the offending key: {replay_body}"
    );

    // A distinct key on the same route still executes normally.
    let (fresh_status, _) = post_authed_with_key(&router, uri, &Uuid::now_v7().to_string()).await;
    assert_eq!(fresh_status, StatusCode::OK);
}

#[tokio::test]
async fn stop_action_completes_with_valid_token() {
    let (status, body) = post_authed(&app(), "/api/v1/container/1/actions/stop?engine=mock").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "completed");
    assert_eq!(body["kind"], "container");
    assert_eq!(body["id"], "1");
    assert_eq!(body["action"], "stop");
    assert_eq!(body["engine"], "mock");
}

#[tokio::test]
async fn every_action_segment_is_dispatched() {
    for verb in ["start", "stop", "restart", "kill", "remove"] {
        let uri = format!("/api/v1/pod/p42/actions/{verb}?engine=mock");
        let (status, body) = post_authed(&app(), &uri).await;
        assert_eq!(status, StatusCode::OK, "{verb} status");
        assert_eq!(body["action"], verb);
        assert_eq!(body["kind"], "pod");
    }
}

#[tokio::test]
async fn unknown_action_segment_is_bad_request() {
    let (status, _) = post_authed(&app(), "/api/v1/container/1/actions/explode?engine=mock").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn unknown_kind_segment_is_bad_request() {
    let (status, _) = post_authed(&app(), "/api/v1/widget/1/actions/stop?engine=mock").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn invalid_resource_id_is_bad_request_before_engine_call() {
    let (status, _) =
        post_authed(&app(), "/api/v1/container/.bad-id/actions/stop?engine=mock").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = post_authed(&app(), "/api/v1/container/1/actions/stop").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "missing engine rejected");
}
