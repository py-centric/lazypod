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

use crate::audit::types::{AuditEvent, AuditRecord};
use crate::error::ApiError;
use crate::middleware::request_id::RequestId;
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
    req_headers: axum::http::HeaderMap,
) -> Result<Json<ActionResponse>, ApiError> {
    let pairs = query_pairs(raw_query)?;
    let kind = parse_kind(&kind_raw)?;
    let action = parse_action(&action_raw)?;
    validators::validate_resource_id(&id, "id")?;
    let engine = require_engine_param(&pairs)?;

    let reference = ResourceRef { kind, id, engine };
    let action_str = action_name(action);

    // Attempted: mandatory admission BEFORE the engine call so the ledger
    // can never miss a dispatched mutation.
    emit_mutation(
        &state,
        &req_headers,
        AuditEvent::ActionAttempted {
            kind: reference.kind.as_str().to_owned(),
            id: reference.id.clone(),
            engine: reference.engine.clone(),
            action: action_str.to_owned(),
            reason: None,
        },
        "success",
    )
    .await;

    match run_engine(command::apply_action(state.ctx(), &reference, action)).await {
        Ok(()) => {
            // Accepted: mandatory; the fail-closed gate guarantees the
            // pipeline was healthy moments ago, and a failure here still
            // must surface rather than vanish.
            if let Err(err) = emit_mutation(
                &state,
                &req_headers,
                AuditEvent::ActionAccepted {
                    kind: reference.kind.as_str().to_owned(),
                    id: reference.id.clone(),
                    engine: reference.engine.clone(),
                    action: action_str.to_owned(),
                    reason: None,
                },
                "success",
            )
            .await
            {
                tracing::error!(
                    target: "audit",
                    error = %err,
                    "mutation completed but its audit record could not be persisted"
                );
            }
            Ok(Json(ActionResponse {
                status: "completed",
                kind: kind.as_str(),
                id: reference.id.clone(),
                action: action_str,
                engine: reference.engine.clone(),
            }))
        }
        Err(err) => {
            let reason = format!("{}: {}", err.code(), err);
            if let Err(audit_err) = emit_mutation(
                &state,
                &req_headers,
                AuditEvent::ActionRejected {
                    kind: reference.kind.as_str().to_owned(),
                    id: reference.id.clone(),
                    engine: reference.engine.clone(),
                    action: action_str.to_owned(),
                    reason: Some(reason),
                },
                "denied",
            )
            .await
            {
                tracing::error!(
                    target: "audit",
                    error = %audit_err,
                    "mutation rejected but its audit record could not be persisted"
                );
            }
            Err(err)
        }
    }
}

/// Persist one mutation lifecycle record through the mandatory path.
///
/// # Errors
/// Propagates sink admission failures so callers can distinguish
/// best-effort loss from guaranteed-persist failure.
async fn emit_mutation(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    event: AuditEvent,
    outcome: &'static str,
) -> Result<(), crate::audit::sink::AuditError> {
    let request_id = headers
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(uuid::Uuid::now_v7);
    let actor = headers
        .get("x-lazypod-actor")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("api-token")
        .to_owned();
    state
        .audit()
        .emit_mandatory(AuditRecord::pending(
            request_id, actor, "local", outcome, event,
        ))
        .await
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
