// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Shared harness for router integration tests.
//!
//! Builds an [`AppState`] around the deterministic [`MockEngine`] and a
//! bearer credential hashed with production Argon2 parameters, then drives
//! the real layered router through `tower::ServiceExt::oneshot`.
//!
//! Each integration binary consumes a subset of these helpers, hence the
//! blanket `dead_code` allowance.

#![allow(dead_code)]

use std::sync::{Arc, OnceLock};

use axum::body::Body;
use axum::http::header::AUTHORIZATION;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use lazypod_core::testutil::MockEngine;
use lazypod_server::auth::{hash_secret, AuthVerifier};
use lazypod_server::state::AppState;
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;

/// Plaintext credential every test authenticates with.
pub const TEST_TOKEN: &str = "integration-test-token-0123456789";

/// Stub client returning exactly one fixture per collection, attributed
/// permanently to [`Self::TAG`] no matter which engines are requested.
///
/// Unlike [`MockEngine`] (which mirrors the requested engine into the
/// fixture), this makes server-side engine filtering observable.
pub struct FixedAttributionEngine;

impl FixedAttributionEngine {
    pub const TAG: &'static str = "fixed";
}

#[async_trait::async_trait]
impl lazypod_core::engine::EngineClient for FixedAttributionEngine {
    async fn get_containers(
        &self,
        _engines: &[String],
    ) -> anyhow::Result<Vec<lazypod_core::models::Container>> {
        Ok(vec![lazypod_core::models::Container {
            id: "c-fixed".into(),
            image: "img".into(),
            command: None,
            created: None,
            state: Some(serde_json::Value::String("running".into())),
            status: None,
            names: None,
            name: Some("fixed".into()),
            ports: None,
            pod_id: None,
            pod_name: None,
            mounts: None,
            networks: None,
            size: None,
            engine: Self::TAG.into(),
        }])
    }
    async fn get_images(
        &self,
        _engines: &[String],
    ) -> anyhow::Result<Vec<lazypod_core::models::Image>> {
        Ok(vec![])
    }
    async fn get_volumes(
        &self,
        _engines: &[String],
    ) -> anyhow::Result<Vec<lazypod_core::models::Volume>> {
        Ok(vec![])
    }
    async fn get_networks(
        &self,
        _engines: &[String],
    ) -> anyhow::Result<Vec<lazypod_core::models::Network>> {
        Ok(vec![])
    }
    async fn get_pods(
        &self,
        _engines: &[String],
    ) -> anyhow::Result<Vec<lazypod_core::models::Pod>> {
        Ok(vec![])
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
        _engine: &str,
        _id: &str,
        _action: lazypod_core::ResourceAction,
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
        _engines: &[String],
        _term: &str,
    ) -> anyhow::Result<Vec<lazypod_core::models::SearchResult>> {
        MockEngine.search_images(_engines, _term).await
    }
    async fn pull_image(&self, _engine: &str, _image: &str) -> anyhow::Result<()> {
        Ok(())
    }
    async fn action_image(
        &self,
        _engine: &str,
        _id: &str,
        _action: lazypod_core::ResourceAction,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn action_volume(
        &self,
        _engine: &str,
        _id: &str,
        _action: lazypod_core::ResourceAction,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn action_network(
        &self,
        _engine: &str,
        _id: &str,
        _action: lazypod_core::ResourceAction,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn action_pod(
        &self,
        _engine: &str,
        _id: &str,
        _action: lazypod_core::ResourceAction,
    ) -> anyhow::Result<()> {
        Ok(())
    }
    async fn get_container_inspect(&self, _engine: &str, _id: &str) -> anyhow::Result<String> {
        MockEngine.get_container_inspect(_engine, _id).await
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

fn test_state() -> AppState {
    let phc = hash_secret(TEST_TOKEN).expect("production-param hashing");
    let verifier = AuthVerifier::from_stored_hash(phc);
    AppState::new(Arc::new(MockEngine), vec!["mock".to_owned()], verifier)
}

/// Router wired to the fixed-attribution stub: ideal for asserting
/// engine-filter semantics deterministically.
pub fn fixed_engine_app() -> Router {
    static APP: OnceLock<Router> = OnceLock::new();
    APP.get_or_init(|| {
        let phc = hash_secret(TEST_TOKEN).expect("production-param hashing");
        let verifier = AuthVerifier::from_stored_hash(phc);
        let state = AppState::new(
            Arc::new(FixedAttributionEngine),
            vec!["fixed".to_owned(), "spare".to_owned()],
            verifier,
        );
        lazypod_server::routes::build_router(state)
    })
    .clone()
}

/// The fully assembled application router (request-id, tracing, auth).
pub fn app() -> Router {
    static APP: OnceLock<Router> = OnceLock::new();
    APP.get_or_init(|| lazypod_server::routes::build_router(test_state()))
        .clone()
}

/// Issue an unauthenticated GET.
pub async fn get(router: &Router, uri: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("static request parts");
    send(router, request, None).await
}

/// Issue an authenticated GET.
pub async fn get_authed(router: &Router, uri: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("static request parts");
    send(router, request, Some(TEST_TOKEN)).await
}

/// Issue an authenticated POST with an empty body.
///
/// Mutations require a UUID `Idempotency-Key`; each call mints a fresh
/// one so tests never collide inside the shared router's replay guard.
pub async fn post_authed(router: &Router, uri: &str) -> (StatusCode, Value) {
    post_authed_with_key(router, uri, &Uuid::now_v7().to_string()).await
}

/// Issue an authenticated POST carrying an explicit `Idempotency-Key`.
pub async fn post_authed_with_key(router: &Router, uri: &str, key: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("idempotency-key", key)
        .body(Body::empty())
        .expect("static request parts");
    send(router, request, Some(TEST_TOKEN)).await
}

/// Issue an unauthenticated POST with an empty body and a fresh key.
pub async fn post_anonymous(router: &Router, uri: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("idempotency-key", Uuid::now_v7().to_string())
        .body(Body::empty())
        .expect("static request parts");
    send(router, request, None).await
}

async fn send(
    router: &Router,
    mut request: Request<Body>,
    token: Option<&str>,
) -> (StatusCode, Value) {
    if let Some(token) = token {
        let value = format!("Bearer {token}")
            .parse()
            .expect("bearer header value");
        request.headers_mut().insert(AUTHORIZATION, value);
    }

    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("in-memory service call");

    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("response body")
        .to_bytes();

    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, json)
}
