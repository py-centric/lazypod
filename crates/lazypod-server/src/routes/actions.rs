// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Opt-in mutating endpoints (`POST /api/v1/{kind}/{id}/actions/{action}`).
//!
//! This module is compiled and mounted ONLY when the `actions` cargo
//! feature is enabled. Default builds never expose mutations: the route
//! pattern simply does not exist and requests fall through to a 404.

use axum::extract::{Path, RawQuery, State};
use axum::routing::post;
use axum::{Json, Router};
use lazypod_core::command;
use lazypod_core::resource_action::{ResourceAction, ResourceKind};
use lazypod_core::ResourceRef;
use serde::Serialize;

use crate::error::ApiError;
use crate::state::AppState;

use super::pagination::query_pairs;
use super::support::{require_engine_param, run_engine};
use super::validators;

/// Mutation route table, merged into the `/api/v1` nest by the composer.
pub(super) fn action_routes() -> Router<AppState> {
    Router::new().route("/{kind}/{id}/actions/{action}", post(apply_action))
}

#[derive(Debug, Serialize)]
struct ActionResponse {
    status: &'static str,
    kind: &'static str,
    id: String,
    action: &'static str,
    engine: String,
}

async fn apply_action(
    State(state): State<AppState>,
    Path((kind_raw, id, action_raw)): Path<(String, String, String)>,
    RawQuery(raw_query): RawQuery,
) -> Result<Json<ActionResponse>, ApiError> {
    let pairs = query_pairs(raw_query)?;
    let kind = parse_kind(&kind_raw)?;
    let action = parse_action(&action_raw)?;
    validators::validate_resource_id(&id, "id")?;
    let engine = require_engine_param(&pairs)?;

    let reference = ResourceRef { kind, id, engine };

    run_engine(command::apply_action(state.ctx(), &reference, action)).await?;

    Ok(Json(ActionResponse {
        status: "completed",
        kind: kind.as_str(),
        id: reference.id.clone(),
        action: action_name(action),
        engine: reference.engine.clone(),
    }))
}

/// Parse the path kind segment through serde so wire names stay identical
/// to the core enum's `snake_case` renames.
///
/// # Errors
/// Returns [`ApiError::BadRequest`] for unknown kind segments.
fn parse_kind(raw: &str) -> Result<ResourceKind, ApiError> {
    serde_json::from_value(ResourceKindSerde::value(raw)).map_err(|_| {
        ApiError::BadRequest(format!(
            "unknown resource kind {raw:?}; expected one of container, image, volume, network, pod"
        ))
    })
}

/// Parse the path action segment through the same serde contract.
///
/// # Errors
/// Returns [`ApiError::BadRequest`] for unknown action segments.
fn parse_action(raw: &str) -> Result<ResourceAction, ApiError> {
    serde_json::from_value(ResourceKindSerde::value(raw)).map_err(|_| {
        ApiError::BadRequest(format!(
            "unknown action {raw:?}; expected one of start, stop, restart, kill, remove"
        ))
    })
}

/// Render an action back to its canonical `snake_case` wire name.
fn action_name(action: ResourceAction) -> &'static str {
    match action {
        ResourceAction::Start => "start",
        ResourceAction::Stop => "stop",
        ResourceAction::Restart => "restart",
        ResourceAction::Kill => "kill",
        ResourceAction::Remove => "remove",
    }
}

/// Tiny helper wrapping string payloads as JSON values for serde parsing.
struct ResourceKindSerde;

impl ResourceKindSerde {
    fn value(raw: &str) -> serde_json::Value {
        serde_json::Value::String(raw.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parses_known_kinds_and_actions() {
        assert_eq!(
            parse_kind("container").expect("kind"),
            ResourceKind::Container
        );
        assert_eq!(parse_kind("pod").expect("kind"), ResourceKind::Pod);
        assert_eq!(
            parse_action("remove").expect("action"),
            ResourceAction::Remove
        );
        assert_eq!(
            parse_action("restart").expect("action"),
            ResourceAction::Restart
        );
    }

    #[test]
    fn test_rejects_unknown_segments() {
        assert!(matches!(
            parse_kind("containers"),
            Err(ApiError::BadRequest(_))
        ));
        assert!(matches!(parse_kind(""), Err(ApiError::BadRequest(_))));
        assert!(matches!(
            parse_action("delete"),
            Err(ApiError::BadRequest(_))
        ));
        assert!(matches!(parse_action(""), Err(ApiError::BadRequest(_))));
    }

    #[test]
    fn test_action_names_roundtrip_through_wire_names() {
        for raw in ["start", "stop", "restart", "kill", "remove"] {
            let parsed = parse_action(raw).expect("known action");
            assert_eq!(action_name(parsed), raw);
        }
    }
}
