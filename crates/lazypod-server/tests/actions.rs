// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Mutation-endpoint coverage; compiled only with `--features actions`.
//!
//! Asserts the auth matrix (401 without token, 200 with token) and strict
//! segment validation for kind and action.

#![cfg(feature = "actions")]

mod common;

use axum::http::StatusCode;

use common::{app, get, post_anonymous, post_authed};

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
