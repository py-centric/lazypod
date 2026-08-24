// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Negative routing guarantees for default (read-only) builds.
//!
//! Compiled only WITHOUT `--features actions`: mutation routes must never
//! exist, so action POSTs fall through to plain 404s regardless of
//! authentication state.

#![cfg(not(feature = "actions"))]

mod common;

use axum::http::StatusCode;

use common::{app, get, post_anonymous, post_authed};

#[tokio::test]
async fn action_post_is_never_mounted_without_token() {
    let (status, body) =
        post_anonymous(&app(), "/api/v1/container/1/actions/stop?engine=mock").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "not_found");
}

#[tokio::test]
async fn action_post_is_never_mounted_even_with_valid_token() {
    let (status, _) = post_authed(&app(), "/api/v1/container/1/actions/stop?engine=mock").await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "authenticated callers must not discover hidden mutations"
    );
}

#[tokio::test]
async fn version_omits_capabilities_without_actions_feature() {
    let (status, body) = get(&app(), "/version").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.get("capabilities").is_none(),
        "no capability key may appear without the feature: {body}"
    );
}
