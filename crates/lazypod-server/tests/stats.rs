// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Integration tests for `GET /api/v1/stats` (bearer-gated host & pod/container metrics).

mod common;

use axum::http::StatusCode;

use common::{app, get, get_authed};

#[tokio::test]
async fn stats_requires_bearer_auth() {
    let (status, _) = get(&app(), "/api/v1/stats").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn stats_returns_host_and_pod_snapshot_when_authed() {
    let (status, body) = get_authed(&app(), "/api/v1/stats").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["host"].is_object());
    assert!(body["pods"].is_array());
    assert!(body["ungrouped_containers"].is_array());
    assert!(body["collected_at"].is_string());
}
