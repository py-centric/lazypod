// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! API v1 read handlers and their response payloads.

use axum::extract::{Path, RawQuery, State};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use lazypod_core::command;
use lazypod_core::models::{Container, Image, Network, Pod, SearchResult, Volume};
use lazypod_core::resource_action::ResourceKind;
use serde::Serialize;

use crate::audit::redact::{scrub_payload, DenyList};
use crate::error::ApiError;
use crate::state::AppState;

use super::pagination::{query_pairs, ListParams, Paged};
use super::support::{
    self, engine_scope, filter_by_engines, resource_ref, run_engine, validate_engine_filters,
};
use super::validators;

// ─── Response payloads ──────────────────────────────────────────────────────

/// Full inventory snapshot with generation instant.
#[derive(Debug, Serialize)]
pub struct SnapshotResponse {
    pub running: Vec<Container>,
    pub stopped: Vec<Container>,
    pub images: Vec<Image>,
    pub volumes: Vec<Volume>,
    pub networks: Vec<Network>,
    pub pods: Vec<Pod>,
    /// Descriptive failures for categories that degraded to empty lists.
    pub partial_errors: Vec<String>,
    pub generated_at: DateTime<Utc>,
}

impl From<(command::SnapshotData, Vec<String>)> for SnapshotResponse {
    fn from((data, partial_errors): (command::SnapshotData, Vec<String>)) -> Self {
        Self {
            running: data.running,
            stopped: data.stopped,
            images: data.images,
            volumes: data.volumes,
            networks: data.networks,
            pods: data.pods,
            partial_errors,
            generated_at: data.generated_at,
        }
    }
}

#[derive(Debug, Serialize)]
struct LogsResponse {
    logs: Vec<String>,
}

#[derive(Debug, Serialize)]
struct HistoryResponse {
    history: Vec<String>,
}

#[derive(Debug, Serialize)]
struct InspectResponse {
    output: String,
}

#[derive(Debug, Serialize)]
struct SearchResponse {
    results: Vec<SearchResult>,
}

// ─── Route table ────────────────────────────────────────────────────────────

pub(super) fn api_routes() -> Router<AppState> {
    Router::new()
        .route("/snapshot", get(snapshot))
        .route("/containers", get(list_containers))
        .route("/images", get(list_images))
        .route("/volumes", get(list_volumes))
        .route("/networks", get(list_networks))
        .route("/pods", get(list_pods))
        .route("/containers/{id}/logs", get(container_logs))
        .route("/containers/{id}/inspect", get(container_inspect))
        .route("/pods/{id}/logs", get(pod_logs))
        .route("/images/search", get(search_images))
        .route("/images/{id}/history", get(image_history))
}

// ─── Handlers ───────────────────────────────────────────────────────────────

async fn snapshot(State(state): State<AppState>) -> Result<Json<SnapshotResponse>, ApiError> {
    let result = run_engine(command::snapshot(state.ctx())).await?;
    Ok(Json(SnapshotResponse::from(result)))
}

async fn list_containers(
    State(state): State<AppState>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<Paged<Container>>, ApiError> {
    let params = ListParams::from_pairs(&query_pairs(raw_query)?)?;
    validate_engine_filters(state.ctx(), &params)?;
    let scope = engine_scope(state.ctx(), &params);
    let items = run_engine(state.ctx().client.get_containers(&scope)).await?;
    Ok(page(items, &params))
}

async fn list_images(
    State(state): State<AppState>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<Paged<Image>>, ApiError> {
    let params = ListParams::from_pairs(&query_pairs(raw_query)?)?;
    validate_engine_filters(state.ctx(), &params)?;
    let scope = engine_scope(state.ctx(), &params);
    let items = run_engine(state.ctx().client.get_images(&scope)).await?;
    Ok(page(items, &params))
}

async fn list_volumes(
    State(state): State<AppState>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<Paged<Volume>>, ApiError> {
    let params = ListParams::from_pairs(&query_pairs(raw_query)?)?;
    validate_engine_filters(state.ctx(), &params)?;
    let scope = engine_scope(state.ctx(), &params);
    let items = run_engine(state.ctx().client.get_volumes(&scope)).await?;
    Ok(page(items, &params))
}

async fn list_networks(
    State(state): State<AppState>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<Paged<Network>>, ApiError> {
    let params = ListParams::from_pairs(&query_pairs(raw_query)?)?;
    validate_engine_filters(state.ctx(), &params)?;
    let scope = engine_scope(state.ctx(), &params);
    let items = run_engine(state.ctx().client.get_networks(&scope)).await?;
    Ok(page(items, &params))
}

async fn list_pods(
    State(state): State<AppState>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<Paged<Pod>>, ApiError> {
    let params = ListParams::from_pairs(&query_pairs(raw_query)?)?;
    validate_engine_filters(state.ctx(), &params)?;
    let scope = engine_scope(state.ctx(), &params);
    let items = run_engine(state.ctx().client.get_pods(&scope)).await?;
    Ok(page(items, &params))
}

async fn container_logs(
    State(state): State<AppState>,
    Path(id): Path<String>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<LogsResponse>, ApiError> {
    let pairs = query_pairs(raw_query)?;
    let reference = resource_ref(ResourceKind::Container, &id, &pairs)?;
    let tail = validators::parse_tail(super::support::param_value(&pairs, "tail"))?;
    let logs = run_engine(command::container_logs(state.ctx(), &reference, tail)).await?;
    Ok(Json(LogsResponse {
        logs: scrub_logs(logs),
    }))
}

async fn pod_logs(
    State(state): State<AppState>,
    Path(id): Path<String>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<LogsResponse>, ApiError> {
    let pairs = query_pairs(raw_query)?;
    let reference = resource_ref(ResourceKind::Pod, &id, &pairs)?;
    let tail = validators::parse_tail(super::support::param_value(&pairs, "tail"))?;
    let logs = run_engine(command::pod_logs(state.ctx(), &reference, tail)).await?;
    Ok(Json(LogsResponse {
        logs: scrub_logs(logs),
    }))
}

async fn container_inspect(
    State(state): State<AppState>,
    Path(id): Path<String>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<InspectResponse>, ApiError> {
    let pairs = query_pairs(raw_query)?;
    let reference = resource_ref(ResourceKind::Container, &id, &pairs)?;
    let output = run_engine(command::inspect(state.ctx(), &reference)).await?;
    Ok(Json(InspectResponse {
        output: scrub_inspect_output(&output),
    }))
}

async fn image_history(
    State(state): State<AppState>,
    Path(id): Path<String>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<HistoryResponse>, ApiError> {
    let pairs = query_pairs(raw_query)?;
    let reference = resource_ref(ResourceKind::Image, &id, &pairs)?;
    let history = run_engine(command::image_history(state.ctx(), &reference)).await?;
    Ok(Json(HistoryResponse { history }))
}

async fn search_images(
    State(state): State<AppState>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<SearchResponse>, ApiError> {
    let pairs = query_pairs(raw_query)?;
    let term = super::support::param_value(&pairs, "q")
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .ok_or_else(|| ApiError::BadRequest("q query parameter is required".to_owned()))?;
    let results = run_engine(command::search_images(state.ctx(), term)).await?;
    Ok(Json(SearchResponse { results }))
}

// ─── Redaction helpers ──────────────────────────────────────────────────────

/// Scrub every log line through the compiled deny list before the
/// response is serialized.
fn scrub_logs(logs: Vec<String>) -> Vec<String> {
    let deny = DenyList::default_list();
    logs.into_iter()
        .map(|line| deny.scrub_string(&line).into_owned())
        .collect()
}

/// Redact an inspect payload.
///
/// Engine inspect output is normally a JSON document: it is parsed,
/// scrubbed structurally and re-serialized. Non-JSON output falls back to
/// pattern-scanning the raw string.
fn scrub_inspect_output(raw: &str) -> String {
    let deny = DenyList::default_list();
    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(mut parsed) => {
            scrub_payload(&mut parsed, deny);
            parsed.to_string()
        }
        Err(_) => deny.scrub_string(raw).into_owned(),
    }
}

fn page<T: support::HasEngine>(items: Vec<T>, params: &ListParams) -> Json<Paged<T>> {
    Json(Paged::new(
        filter_by_engines(items, params),
        params.offset,
        params.limit,
    ))
}
