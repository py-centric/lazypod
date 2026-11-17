// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Host and per-pod / per-container live resource stats route (`GET /api/v1/stats`).

use axum::extract::{RawQuery, State};
use axum::routing::get;
use axum::{Json, Router};
use lazypod_core::models::{build_resource_stats_snapshot, ResourceStatsSnapshot};

use crate::error::ApiError;
use crate::state::AppState;

use super::pagination::{query_pairs, ListParams};
use super::support::{engine_scope, run_engine, validate_engine_filters};

pub fn router() -> Router<AppState> {
    Router::new().route("/stats", get(get_stats))
}

async fn get_stats(
    State(state): State<AppState>,
    RawQuery(raw): RawQuery,
) -> Result<Json<ResourceStatsSnapshot>, ApiError> {
    let pairs = query_pairs(raw)?;
    let params = ListParams::from_pairs(&pairs)?;
    let ctx = state.ctx();
    validate_engine_filters(ctx, &params)?;
    let scope = engine_scope(ctx, &params);

    let (host, pods, containers, raw_stats) = tokio::join!(
        ctx.client.get_host_metrics(),
        run_engine(ctx.client.get_pods(&scope)),
        run_engine(ctx.client.get_containers(&scope)),
        run_engine(ctx.client.get_container_stats(&scope)),
    );

    let pods = pods.unwrap_or_default();
    let containers = containers.unwrap_or_default();
    let raw_stats = raw_stats.unwrap_or_default();

    Ok(Json(build_resource_stats_snapshot(
        host,
        &pods,
        &containers,
        raw_stats,
    )))
}
