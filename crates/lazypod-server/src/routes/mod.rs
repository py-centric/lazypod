// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Read-only REST surface over lazypod-core headless commands.
//!
//! Router composition:
//! - public: `/healthz`, `/health/liveness`, `/health/readiness`, `/version`
//! - protected (`/api/v1`, bearer-gated): snapshot, paged collections,
//!   logs, inspect, image history, registry search and the ADR-0004
//!   WebSocket event stream at `/api/v1/events`.
//!
//! Mutating action routes live in `actions` and mount only when the
//! opt-in `actions` cargo feature is compiled in.

use axum::middleware as axum_mw;
use axum::routing::get;
use axum::{Json, Router};

use crate::audit::gate::enforce_audit_gate;
use crate::error::ApiError;
use crate::middleware::{propagate, require_bearer};
use crate::state::AppState;

#[cfg(feature = "actions")]
pub mod actions;
pub mod health;
pub mod pagination;
pub mod resources;
pub mod stats;
pub mod support;
pub mod validators;
pub mod ws;
pub mod ws_refresh;

pub use resources::SnapshotResponse;

#[derive(Debug, serde::Serialize)]
struct Healthz {
    status: &'static str,
}

#[derive(Debug, serde::Serialize)]
struct VersionPayload {
    name: &'static str,
    version: &'static str,
    api_version: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    capabilities: Vec<&'static str>,
}

/// Compile-time capability advertisement: `["actions"]` only when built
/// with the opt-in `actions` feature; empty (and omitted on the wire)
/// otherwise.
fn capabilities() -> Vec<&'static str> {
    #[cfg(feature = "actions")]
    {
        vec!["actions"]
    }
    #[cfg(not(feature = "actions"))]
    {
        Vec::new()
    }
}

/// Compose the API v1 route table, merging mutation routes only when the
/// `actions` feature is compiled in.
fn api_routes() -> Router<AppState> {
    let base = resources::api_routes()
        .merge(stats::router())
        .merge(ws::router());

    #[cfg(feature = "actions")]
    let base = base.merge(actions::action_routes());

    base
}

/// Full application router.
///
/// Layer order (outermost first): request-id propagation, request-duration
/// histogram, HTTP tracing, then, scoped strictly to the `/api/v1` nest:
/// bearer auth followed by the fail-closed audit gate (mutations only).
/// Unmatched paths fall through to envelope-rendering 404s without
/// touching the auth gate.
pub fn build_router(state: AppState) -> Router {
    // route_layer calls compose outermost-last: adding the gate first
    // places it INSIDE auth so unauthenticated traffic never learns audit
    // health from a 503.
    let api = api_routes()
        .fallback(api_fallback)
        .route_layer(axum_mw::from_fn_with_state(
            state.clone(),
            enforce_audit_gate,
        ))
        .route_layer(axum_mw::from_fn_with_state(state.clone(), require_bearer));

    Router::new()
        .route("/healthz", get(healthz))
        .route("/health/liveness", get(health::liveness))
        .route("/health/readiness", get(health::readiness))
        .route("/robots.txt", get(robots_txt))
        .route("/version", get(version))
        .nest("/api/v1", api)
        .fallback(root_fallback)
        .layer(tower_http::trace::TraceLayer::new_for_http())
        // Latency histogram sits directly inside request-id propagation:
        // measurements cover auth, tracing and handler work for every
        // route (see metrics.rs; SLO p95 < 200 ms / p99 < 500 ms).
        .layer(axum_mw::from_fn(crate::metrics::track_request_duration))
        .layer(axum_mw::from_fn(propagate))
        .with_state(state)
}

async fn healthz() -> Json<Healthz> {
    Json(Healthz { status: "alive" })
}

async fn version() -> Json<VersionPayload> {
    Json(VersionPayload {
        name: crate::SERVER_NAME,
        version: env!("CARGO_PKG_VERSION"),
        api_version: crate::API_VERSION,
        capabilities: capabilities(),
    })
}

/// `GET /robots.txt`: advises crawlers not to index the mutating API
/// surface while permitting public health endpoints.
async fn robots_txt() -> (axum::http::header::HeaderMap, String) {
    let mut headers = axum::http::header::HeaderMap::new();
    headers.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::header::HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    (
        headers,
        "User-agent: *\nDisallow: /api/v1\nAllow: /health\nAllow: /version\n".to_owned(),
    )
}

async fn root_fallback() -> ApiError {
    ApiError::NotFound("no such route".to_owned())
}

async fn api_fallback() -> ApiError {
    ApiError::NotFound("no such API route".to_owned())
}
