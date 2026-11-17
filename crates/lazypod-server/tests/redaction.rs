// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Golden redaction coverage over the assembled router.
//!
//! A stub engine plants known secrets in container inspect output and
//! both log streams; the HTTP responses must contain none of them.

mod common;

use std::sync::Arc;

use async_trait::async_trait;
use axum::http::{header, StatusCode};
use http_body_util::BodyExt;
use lazypod_core::engine::EngineClient;
use lazypod_core::models::{Container, Image, Network, Pod, SearchResult, Volume};
use lazypod_core::ResourceAction;
use lazypod_server::auth::{hash_secret, AuthVerifier};
use lazypod_server::state::AppState;
use serde_json::Value;
use tower::ServiceExt;

/// Planted secrets that must never appear in any response.
const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiI0MiJ9.c2lnbmF0dXJlLWZyYWdtZW50";
const DB_URL: &str = "postgres://admin:planted-pw@db.internal:5432/prod";
const GITHUB_TOKEN: &str = "ghp_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const INLINE_PASSWORD: &str = "hunter2-plaintext";

/// Engine returning inspect/log payloads laced with the planted secrets.
struct SecretEngine;

#[async_trait]
impl EngineClient for SecretEngine {
    async fn get_containers(&self, engines: &[String]) -> anyhow::Result<Vec<Container>> {
        lazypod_core::testutil::MockEngine
            .get_containers(engines)
            .await
    }
    async fn get_images(&self, _engines: &[String]) -> anyhow::Result<Vec<Image>> {
        Ok(vec![])
    }
    async fn get_volumes(&self, _engines: &[String]) -> anyhow::Result<Vec<Volume>> {
        Ok(vec![])
    }
    async fn get_networks(&self, _engines: &[String]) -> anyhow::Result<Vec<Network>> {
        Ok(vec![])
    }
    async fn get_pods(&self, _engines: &[String]) -> anyhow::Result<Vec<Pod>> {
        Ok(vec![])
    }
    async fn get_container_logs(
        &self,
        _engine: &str,
        _id: &str,
        _tail: usize,
    ) -> anyhow::Result<Vec<String>> {
        Ok(vec![
            "boot ok".to_string(),
            format!("dsn={DB_URL}"),
            format!("deploy token {GITHUB_TOKEN} accepted"),
            format!("user password set to {INLINE_PASSWORD}"),
            format!("session jwt {JWT} issued"),
        ])
    }
    async fn get_pod_logs(
        &self,
        _engine: &str,
        _pod_id: &str,
        _tail: usize,
    ) -> anyhow::Result<Vec<String>> {
        Ok(vec![
            format!("pod line with dsn {DB_URL}"),
            format!("pod jwt {JWT}"),
        ])
    }
    async fn action_container(
        &self,
        _engine: &str,
        _id: &str,
        _action: ResourceAction,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn run_container(
        &self,
        _engine: &str,
        _image: &str,
        _name: &str,
        _ports: &str,
        _env: &str,
        _command: &str,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn create_pod(
        &self,
        _engine: &str,
        _name: &str,
        _network: &str,
        _share: &str,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn search_images(
        &self,
        engines: &[String],
        term: &str,
    ) -> anyhow::Result<Vec<SearchResult>> {
        lazypod_core::testutil::MockEngine
            .search_images(engines, term)
            .await
    }
    async fn pull_image(&self, _engine: &str, _image: &str) -> anyhow::Result<()> {
        Ok(())
    }
    async fn action_image(
        &self,
        _engine: &str,
        _id: &str,
        _action: ResourceAction,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn action_volume(
        &self,
        _engine: &str,
        _id: &str,
        _action: ResourceAction,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn action_network(
        &self,
        _engine: &str,
        _id: &str,
        _action: ResourceAction,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn action_pod(
        &self,
        _engine: &str,
        _id: &str,
        _action: ResourceAction,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn get_container_inspect(&self, _engine: &str, _id: &str) -> anyhow::Result<String> {
        // Realistic docker-style inspect fragment carrying credentials.
        Ok(serde_json::json!({
            "Id": "sha256:deadbeef",
            "Config": {
                "Image": "registry.internal/app:1",
                "Env": [
                    "PATH=/usr/bin",
                    format!("DATABASE_URL={DB_URL}"),
                    "GITHUB_TOKEN={GITHUB_TOKEN}"
                ]
            },
            "AuthConfig": {
                "username": "ci-bot",
                "password": INLINE_PASSWORD
            },
            "cert": "-----BEGIN RSA PRIVATE KEY-----MIIEowPlanted"
        })
        .to_string())
    }
    async fn configure_registries(&self, _registries_csv: &str) -> anyhow::Result<()> {
        Ok(())
    }
    async fn prune_images(&self, _engines: &[String], _all: bool) -> anyhow::Result<String> {
        Ok("pruned".into())
    }
    async fn tag_image(
        &self,
        _engine: &str,
        _image_id: &str,
        _target_tag: &str,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn get_image_history(
        &self,
        _engine: &str,
        image_id: &str,
    ) -> anyhow::Result<Vec<String>> {
        Ok(vec![format!("layer of {image_id}")])
    }
}

fn secret_app() -> axum::Router {
    let phc = hash_secret(common::TEST_TOKEN).expect("production-param hashing");
    let verifier = AuthVerifier::from_stored_hash(phc);
    let state = AppState::new(Arc::new(SecretEngine), vec!["mock".to_owned()], verifier);
    lazypod_server::routes::build_router(state)
}

async fn get_authed(uri: &str) -> Value {
    let request = axum::http::Request::builder()
        .uri(uri)
        .header(
            header::AUTHORIZATION,
            format!("Bearer {}", common::TEST_TOKEN),
        )
        .body(axum::body::Body::empty())
        .expect("request");
    let response = secret_app().oneshot(request).await.expect("call");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

fn assert_no_secrets(body: &Value) {
    let raw = body.to_string();
    for secret in [JWT, DB_URL, GITHUB_TOKEN, INLINE_PASSWORD, "planted-pw"] {
        assert!(
            !raw.contains(secret),
            "response must not leak {secret:?}: {raw}"
        );
    }
}

#[tokio::test]
async fn inspect_payload_is_scrubbed() {
    let body = get_authed("/api/v1/containers/c1/inspect?engine=mock").await;
    assert_no_secrets(&body);
    assert!(
        body.to_string().contains("[REDACTED]"),
        "redaction marker expected somewhere: {body}"
    );
}

#[tokio::test]
async fn container_log_lines_are_scrubbed() {
    let body = get_authed("/api/v1/containers/c1/logs?engine=mock&tail=10").await;
    assert_no_secrets(&body);
    let lines = body["logs"].as_array().expect("logs array");
    assert_eq!(lines.len(), 5, "all lines still delivered");
    assert!(lines[0] == "boot ok", "clean lines untouched");
}

#[tokio::test]
async fn pod_log_lines_are_scrubbed() {
    let body = get_authed("/api/v1/pods/p1/logs?engine=mock&tail=10").await;
    assert_no_secrets(&body);
}
