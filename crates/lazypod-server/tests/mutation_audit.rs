// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Mutation audit-trail coverage; compiled only with `--features actions`.
//!
//! Every dispatched action must land an attempted+accepted or
//! attempted+rejected pair in the ledger - the tamper-evident chain must
//! be blind to nothing.

#![cfg(feature = "actions")]

mod common;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::http::{header, StatusCode};
use http_body_util::BodyExt;
use lazypod_core::engine::EngineClient;
use lazypod_core::models::{Container, Image, Network, Pod, SearchResult, Volume};
use lazypod_core::testutil::MockEngine;
use lazypod_core::ResourceAction;
use lazypod_server::audit::sink::{AuditError, AuditSink};
use lazypod_server::audit::types::{AuditEvent, AuditRecord};
use lazypod_server::auth::{hash_secret, AuthVerifier};
use lazypod_server::state::AppState;
use serde_json::Value;
use tower::ServiceExt;

use common::TEST_TOKEN;

/// Sink capturing every persisted record for assertions.
#[derive(Default)]
struct RecordingSink {
    records: Mutex<Vec<String>>,
    /// Canonical JSON of every record, for correlation-detail assertions.
    raw: Mutex<Vec<String>>,
}

impl RecordingSink {
    fn events(&self) -> Vec<String> {
        self.records.lock().expect("no poison").clone()
    }

    fn raw_lines(&self) -> Vec<String> {
        self.raw.lock().expect("no poison").clone()
    }
}

#[async_trait]
impl AuditSink for RecordingSink {
    async fn record(&self, record: AuditRecord) -> Result<(), AuditError> {
        // Serialize before the match: the tag computation partially moves
        // fields out of the event payload.
        self.raw
            .lock()
            .expect("no poison")
            .push(serde_json::to_string(&record).expect("record serializes"));
        let tag = match record.event {
            AuditEvent::ActionAttempted { kind, action, .. } => {
                format!("attempted:{kind}:{action}")
            }
            AuditEvent::ActionAccepted { kind, action, .. } => {
                format!("accepted:{kind}:{action}")
            }
            AuditEvent::ActionRejected { kind, .. } => format!("rejected:{kind}"),
            _ => "other".to_owned(),
        };
        self.records.lock().expect("no poison").push(tag);
        Ok(())
    }

    fn health(&self) -> lazypod_server::audit::sink::SinkHealth {
        lazypod_server::audit::sink::SinkHealth::Healthy
    }

    async fn flush(&self) {}
}

/// Engine double whose container actions fail on demand.
struct FailWhenFlagged {
    fail_actions: bool,
}

#[async_trait]
impl EngineClient for FailWhenFlagged {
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
    async fn get_image_history(&self, engine: &str, image_id: &str) -> anyhow::Result<Vec<String>> {
        MockEngine.get_image_history(engine, image_id).await
    }
    async fn get_container_inspect(&self, engine: &str, id: &str) -> anyhow::Result<String> {
        MockEngine.get_container_inspect(engine, id).await
    }
    async fn search_images(
        &self,
        engines: &[String],
        term: &str,
    ) -> anyhow::Result<Vec<SearchResult>> {
        MockEngine.search_images(engines, term).await
    }
    async fn configure_registries(&self, registries_csv: &str) -> anyhow::Result<()> {
        MockEngine.configure_registries(registries_csv).await
    }
    async fn prune_images(&self, engines: &[String], all: bool) -> anyhow::Result<String> {
        MockEngine.prune_images(engines, all).await
    }
    async fn pull_image(&self, engine: &str, image: &str) -> anyhow::Result<()> {
        MockEngine.pull_image(engine, image).await
    }
    async fn tag_image(
        &self,
        engine: &str,
        image_id: &str,
        target_tag: &str,
    ) -> anyhow::Result<()> {
        MockEngine.tag_image(engine, image_id, target_tag).await
    }
    async fn create_pod(
        &self,
        engine: &str,
        name: &str,
        network: &str,
        share: &str,
    ) -> anyhow::Result<()> {
        MockEngine.create_pod(engine, name, network, share).await
    }
    async fn run_container(
        &self,
        engine: &str,
        image_id: &str,
        name: &str,
        ports: &str,
        env: &str,
        command: &str,
    ) -> anyhow::Result<()> {
        MockEngine
            .run_container(engine, image_id, name, ports, env, command)
            .await
    }
    async fn action_volume(
        &self,
        engine: &str,
        id: &str,
        action: ResourceAction,
    ) -> anyhow::Result<()> {
        MockEngine.action_volume(engine, id, action).await
    }
    async fn action_network(
        &self,
        engine: &str,
        id: &str,
        action: ResourceAction,
    ) -> anyhow::Result<()> {
        MockEngine.action_network(engine, id, action).await
    }
    async fn action_pod(
        &self,
        engine: &str,
        id: &str,
        action: ResourceAction,
    ) -> anyhow::Result<()> {
        MockEngine.action_pod(engine, id, action).await
    }
    async fn action_image(
        &self,
        engine: &str,
        id: &str,
        action: ResourceAction,
    ) -> anyhow::Result<()> {
        MockEngine.action_image(engine, id, action).await
    }
    async fn action_container(
        &self,
        _engine: &str,
        _id: &str,
        _action: ResourceAction,
    ) -> anyhow::Result<()> {
        if self.fail_actions {
            anyhow::bail!("engine refused the operation")
        }
        Ok(())
    }
}

fn app_with_sink(fail_actions: bool) -> (axum::Router, Arc<RecordingSink>) {
    let sink = Arc::new(RecordingSink::default());
    let phc = hash_secret(TEST_TOKEN).expect("production-param hashing");
    let verifier = AuthVerifier::from_stored_hash(phc);
    let handle = lazypod_server::audit::writer::AuditHandle::spawn(sink.clone());
    let state = AppState::new_with_audit(
        Arc::new(FailWhenFlagged { fail_actions }),
        vec!["mock".to_owned()],
        verifier,
        handle,
    );
    (lazypod_server::routes::build_router(state), sink)
}

async fn post(router: &axum::Router, uri: &str) -> (StatusCode, Value) {
    post_with_key(&router, uri, &uuid::Uuid::now_v7().to_string()).await
}

async fn post_with_key(router: &axum::Router, uri: &str, key: &str) -> (StatusCode, Value) {
    let request = axum::http::Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {TEST_TOKEN}"))
        .header("idempotency-key", key)
        .body(axum::body::Body::empty())
        .expect("request");
    let response = router.clone().oneshot(request).await.expect("call");
    let status = response.status();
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
    (status, json)
}

async fn wait_for(sink: &RecordingSink, count: usize) {
    for _ in 0..100 {
        if sink.events().len() >= count {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn successful_action_records_attempted_then_accepted() {
    let (router, sink) = app_with_sink(false);

    let (status, _) = post(&router, "/api/v1/container/c1/actions/stop?engine=mock").await;
    assert_eq!(status, StatusCode::OK);

    wait_for(&sink, 2).await;
    // The ledger also carries the request's own AuthSuccess frame; the
    // mutation pair must be present in order regardless.
    let events = sink.events();
    let attempted = events.iter().position(|e| e.starts_with("attempted:"));
    assert_eq!(
        attempted.map(|i| &events[i]),
        Some(&"attempted:container:stop".to_owned())
    );
    assert!(events.contains(&"accepted:container:stop".to_owned()));
    assert!(
        events
            .iter()
            .position(|e| e.starts_with("accepted:"))
            .unwrap()
            > attempted.expect("attempted present"),
        "accepted must follow attempted"
    );
}

#[tokio::test]
async fn failed_action_records_attempted_then_rejected() {
    let (router, sink) = app_with_sink(true);

    let (status, _) = post(&router, "/api/v1/container/c1/actions/start?engine=mock").await;
    assert_ne!(status, StatusCode::OK);

    wait_for(&sink, 3).await;
    let events = sink.events();
    assert!(
        events.contains(&"attempted:container:start".to_owned()),
        "{events:?}"
    );
    assert!(
        events.iter().any(|e| e.starts_with("rejected:container")),
        "rejected must be recorded: {events:?}"
    );
}

#[tokio::test]
async fn audit_records_carry_the_idempotency_key() {
    let (router, sink) = app_with_sink(false);
    let key = uuid::Uuid::now_v7().to_string();

    let (status, _) = post_with_key(
        &router,
        "/api/v1/container/c1/actions/stop?engine=mock",
        &key,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    wait_for(&sink, 2).await;
    let raw_lines = sink.raw_lines();
    let carrying: Vec<&String> = raw_lines
        .iter()
        .filter(|line| line.contains(&format!("\"idempotency_key\":\"{key}\"")))
        .collect();
    assert!(
        carrying.len() >= 2,
        "attempted and accepted frames must both carry the key: {raw_lines:?}"
    );
}
