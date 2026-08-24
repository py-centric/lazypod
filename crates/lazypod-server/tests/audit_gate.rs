// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Fail-closed audit-gate coverage; compiled only with `--features actions`.
//!
//! When the audit pipeline is not healthy, mutating requests must be
//! rejected with `503 audit_unavailable` BEFORE any engine invocation,
//! while read paths keep serving.

#![cfg(feature = "actions")]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use axum::http::{header, StatusCode};
use http_body_util::BodyExt;
use lazypod_core::engine::EngineClient;
use lazypod_core::models::{Container, Image, Network, Pod, SearchResult, Volume};
use lazypod_core::testutil::MockEngine;
use lazypod_core::ResourceAction;
use lazypod_server::audit::sink::{AuditError, AuditSink};
use lazypod_server::auth::{hash_secret, AuthVerifier};
use lazypod_server::state::AppState;
use serde_json::Value;
use tower::ServiceExt;

use common::TEST_TOKEN;

/// Engine double that counts every mutation invocation it receives.
struct CountingMutationEngine {
    invocations: AtomicUsize,
}

impl CountingMutationEngine {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            invocations: AtomicUsize::new(0),
        })
    }

    fn count(&self) -> usize {
        self.invocations.load(Ordering::SeqCst)
    }

    fn bump(&self) -> usize {
        self.invocations.fetch_add(1, Ordering::SeqCst)
    }
}

#[async_trait]
impl EngineClient for CountingMutationEngine {
    async fn get_containers(&self, engines: &[String]) -> anyhow::Result<Vec<Container>> {
        MockEngine.get_containers(engines).await
    }
    async fn get_images(&self, engines: &[String]) -> anyhow::Result<Vec<Image>> {
        MockEngine.get_images(engines).await
    }
    async fn get_volumes(&self, engines: &[String]) -> anyhow::Result<Vec<Volume>> {
        MockEngine.get_volumes(engines).await
    }
    async fn get_networks(&self, engines: &[String]) -> anyhow::Result<Vec<Network>> {
        MockEngine.get_networks(engines).await
    }
    async fn get_pods(&self, engines: &[String]) -> anyhow::Result<Vec<Pod>> {
        MockEngine.get_pods(engines).await
    }
    async fn get_container_logs(
        &self,
        engine: &str,
        id: &str,
        tail: usize,
    ) -> anyhow::Result<Vec<String>> {
        MockEngine.get_container_logs(engine, id, tail).await
    }
    async fn get_pod_logs(
        &self,
        engine: &str,
        pod_id: &str,
        tail: usize,
    ) -> anyhow::Result<Vec<String>> {
        MockEngine.get_pod_logs(engine, pod_id, tail).await
    }
    async fn action_container(
        &self,
        engine: &str,
        id: &str,
        action: ResourceAction,
    ) -> anyhow::Result<()> {
        self.bump();
        MockEngine.action_container(engine, id, action).await
    }
    async fn run_container(
        &self,
        engine: &str,
        image: &str,
        name: &str,
        ports: &str,
        env: &str,
        command: &str,
    ) -> anyhow::Result<()> {
        self.bump();
        MockEngine
            .run_container(engine, image, name, ports, env, command)
            .await
    }
    async fn create_pod(
        &self,
        engine: &str,
        name: &str,
        network: &str,
        share: &str,
    ) -> anyhow::Result<()> {
        self.bump();
        MockEngine.create_pod(engine, name, network, share).await
    }
    async fn search_images(
        &self,
        engines: &[String],
        term: &str,
    ) -> anyhow::Result<Vec<SearchResult>> {
        MockEngine.search_images(engines, term).await
    }
    async fn pull_image(&self, engine: &str, image: &str) -> anyhow::Result<()> {
        self.bump();
        MockEngine.pull_image(engine, image).await
    }
    async fn action_image(
        &self,
        engine: &str,
        id: &str,
        action: ResourceAction,
    ) -> anyhow::Result<()> {
        self.bump();
        MockEngine.action_image(engine, id, action).await
    }
    async fn action_volume(
        &self,
        engine: &str,
        id: &str,
        action: ResourceAction,
    ) -> anyhow::Result<()> {
        self.bump();
        MockEngine.action_volume(engine, id, action).await
    }
    async fn action_network(
        &self,
        engine: &str,
        id: &str,
        action: ResourceAction,
    ) -> anyhow::Result<()> {
        self.bump();
        MockEngine.action_network(engine, id, action).await
    }
    async fn action_pod(
        &self,
        engine: &str,
        id: &str,
        action: ResourceAction,
    ) -> anyhow::Result<()> {
        self.bump();
        MockEngine.action_pod(engine, id, action).await
    }
    async fn get_container_inspect(&self, engine: &str, id: &str) -> anyhow::Result<String> {
        MockEngine.get_container_inspect(engine, id).await
    }
    async fn configure_registries(&self, registries_csv: &str) -> anyhow::Result<()> {
        MockEngine.configure_registries(registries_csv).await
    }
    async fn prune_images(&self, engines: &[String], all: bool) -> anyhow::Result<String> {
        self.bump();
        MockEngine.prune_images(engines, all).await
    }
    async fn tag_image(
        &self,
        engine: &str,
        image_id: &str,
        target_tag: &str,
    ) -> anyhow::Result<()> {
        self.bump();
        MockEngine.tag_image(engine, image_id, target_tag).await
    }
    async fn get_image_history(&self, engine: &str, image_id: &str) -> anyhow::Result<Vec<String>> {
        MockEngine.get_image_history(engine, image_id).await
    }
}

/// Sink that refuses everything and always reports down.
struct FailingSink;

#[async_trait]
impl AuditSink for FailingSink {
    async fn record(
        &self,
        _record: lazypod_server::audit::types::AuditRecord,
    ) -> Result<(), AuditError> {
        Err(AuditError::Unavailable("injected outage".to_owned()))
    }

    fn health(&self) -> lazypod_server::audit::sink::SinkHealth {
        lazypod_server::audit::sink::SinkHealth::Down
    }

    async fn flush(&self) {}
}

fn app_with_failing_audit() -> (axum::Router, Arc<CountingMutationEngine>) {
    let engine = CountingMutationEngine::new();
    let phc = hash_secret(TEST_TOKEN).expect("production-param hashing");
    let verifier = AuthVerifier::from_stored_hash(phc);
    let handle = lazypod_server::audit::writer::AuditHandle::spawn(Arc::new(FailingSink));
    let state = AppState::new_with_audit(
        engine.clone() as Arc<dyn EngineClient>,
        vec!["mock".to_owned()],
        verifier,
        handle,
    );
    (lazypod_server::routes::build_router(state), engine)
}

async fn post(router: &axum::Router, uri: &str) -> (StatusCode, Option<String>, Value) {
    let request = axum::http::Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {TEST_TOKEN}"))
        .header("idempotency-key", uuid::Uuid::now_v7().to_string())
        .body(axum::body::Body::empty())
        .expect("request");
    let response = router.clone().oneshot(request).await.expect("call");

    let status = response.status();
    let retry_after = response
        .headers()
        .get(header::RETRY_AFTER)
        .map(|value| value.to_str().expect("ascii").to_owned());
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, retry_after, json)
}

#[tokio::test]
async fn mutation_is_rejected_503_before_engine_during_audit_outage() {
    let (router, engine) = app_with_failing_audit();

    let (status, retry_after, body) =
        post(&router, "/api/v1/container/1/actions/stop?engine=mock").await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(retry_after.as_deref(), Some("5"), "Retry-After 5 required");
    // RFC 7807 envelope: machine code rides as the `code` extension member.
    assert_eq!(body["code"], "audit_unavailable", "envelope: {body}");
    assert_eq!(body["type"], "about:blank", "envelope: {body}");
    assert_eq!(body["status"], 503, "envelope: {body}");
    assert_eq!(body["title"], "Service Unavailable", "envelope: {body}");
    assert!(body["detail"].is_string(), "envelope: {body}");
    assert!(
        body["request_id"].is_string(),
        "correlation id must be present: {body}"
    );
    assert_eq!(
        engine.count(),
        0,
        "no engine invocation may occur while auditing is unavailable"
    );
}

#[tokio::test]
async fn reads_remain_available_during_audit_outage() {
    let (router, _engine) = app_with_failing_audit();

    let request = axum::http::Request::builder()
        .uri("/api/v1/snapshot")
        .header(header::AUTHORIZATION, format!("Bearer {TEST_TOKEN}"))
        .body(axum::body::Body::empty())
        .expect("request");
    let response = router.oneshot(request).await.expect("call");
    assert_eq!(
        response.status(),
        StatusCode::OK,
        "read paths must stay open"
    );
}

#[tokio::test]
async fn unauthenticated_mutations_still_see_401_not_gate_503() {
    // Auth wraps the gate: credential failures take precedence.
    let (router, _engine) = app_with_failing_audit();

    let request = axum::http::Request::builder()
        .method("POST")
        .uri("/api/v1/container/1/actions/stop?engine=mock")
        .body(axum::body::Body::empty())
        .expect("request");
    let response = router.oneshot(request).await.expect("call");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
