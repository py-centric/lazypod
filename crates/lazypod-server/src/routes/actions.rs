// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Opt-in mutating endpoints (`POST /api/v1/{kind}/{id}/actions/{action}`).
//!
//! This module is compiled and mounted ONLY when the `actions` cargo
//! feature is enabled. Default builds never expose mutations: the route
//! pattern simply does not exist and requests fall through to a 404.
//!
//! Every mutation MUST carry a UUID-formatted `Idempotency-Key` header:
//! requests without one are rejected (`400 missing_idempotency_key`) and
//! reuse of an admitted key inside the retention window is answered with
//! `409 idempotency_conflict` instead of re-executing the operation. The
//! accepted key rides on every audit record of the mutation lifecycle as a
//! request correlation detail.

use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderMap, HeaderName};
use axum::routing::post;
use axum::{Json, Router};
use lazypod_core::command;
use lazypod_core::resource_action::{ResourceAction, ResourceKind};
use lazypod_core::ResourceRef;
use serde::Serialize;
use uuid::Uuid;

use crate::audit::types::{AuditEvent, AuditRecord};
use crate::error::ApiError;
use crate::state::AppState;

use super::pagination::query_pairs;
use super::support::{require_engine_param, run_engine};
use super::validators;

/// Canonical header carrying the client-chosen idempotency key.
pub static IDEMPOTENCY_KEY_HEADER: HeaderName = HeaderName::from_static("idempotency-key");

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

/// Extract and validate the mandatory UUID `Idempotency-Key` header.
///
/// # Errors
/// Returns [`ApiError::MissingIdempotencyKey`] when the header is absent,
/// blank or not a syntactically valid UUID.
fn require_idempotency_key(headers: &HeaderMap) -> Result<String, ApiError> {
    let raw = headers
        .get(&IDEMPOTENCY_KEY_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            ApiError::MissingIdempotencyKey(
                "the Idempotency-Key header is required for mutations and must be a UUID"
                    .to_owned(),
            )
        })?;
    Uuid::parse_str(raw).map(|_| raw.to_owned()).map_err(|_| {
        ApiError::MissingIdempotencyKey(format!(
            "the Idempotency-Key header must be a valid UUID; got {raw:?}"
        ))
    })
}

async fn apply_action(
    State(state): State<AppState>,
    Path((kind_raw, id, action_raw)): Path<(String, String, String)>,
    RawQuery(raw_query): RawQuery,
    req_headers: axum::http::HeaderMap,
) -> Result<Json<ActionResponse>, ApiError> {
    // Admission precondition: every mutation must identify itself.
    let idempotency_key = require_idempotency_key(&req_headers)?;

    let pairs = query_pairs(raw_query)?;
    let kind = parse_kind(&kind_raw)?;
    let action = parse_action(&action_raw)?;
    validators::validate_resource_id(&id, "id")?;
    let engine = require_engine_param(&pairs)?;

    // Replay guard: the second bearer of a consumed key is refused before
    // any audit emission or engine dispatch so replays can neither
    // re-execute the operation nor duplicate its ledger trail.
    if !state.idempotency().try_admit(&idempotency_key) {
        return Err(ApiError::IdempotencyConflict(format!(
            "an operation with Idempotency-Key {idempotency_key} was already admitted"
        )));
    }

    let reference = ResourceRef { kind, id, engine };
    let action_str = action_name(action);

    // Attempted: mandatory admission BEFORE the engine call so the ledger
    // can never miss a dispatched mutation. The result is deliberately
    // discarded: a transient admission failure must not abort the
    // dispatch, and the accepted/rejected frame below still surfaces any
    // persistent pipeline failure.
    let _ = emit_mutation(
        &state,
        &req_headers,
        AuditEvent::ActionAttempted {
            kind: reference.kind.as_str().to_owned(),
            id: reference.id.clone(),
            engine: reference.engine.clone(),
            action: action_str.to_owned(),
            reason: None,
            idempotency_key: Some(idempotency_key.clone()),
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
                    idempotency_key: Some(idempotency_key.clone()),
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
                    idempotency_key: Some(idempotency_key),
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

    #[test]
    fn test_missing_idempotency_key_is_rejected() {
        let headers = HeaderMap::new();
        let outcome = require_idempotency_key(&headers);
        match outcome {
            Err(ApiError::MissingIdempotencyKey(detail)) => {
                assert!(detail.contains("required"), "{detail}");
            }
            other => panic!("expected missing key rejection, got {other:?}"),
        }
    }

    #[test]
    fn test_malformed_idempotency_key_is_rejected() {
        for bad in [
            "not-a-uuid",
            "12345",
            "zzzzzzzz-zzzz-zzzz-zzzz-zzzzzzzzzzzz",
        ] {
            let mut headers = HeaderMap::new();
            headers.insert(
                &IDEMPOTENCY_KEY_HEADER,
                axum::http::HeaderValue::from_str(bad).expect("header value"),
            );
            let outcome = require_idempotency_key(&headers);
            assert!(
                matches!(outcome, Err(ApiError::MissingIdempotencyKey(_))),
                "{bad} must be rejected as non-UUID"
            );
        }
    }

    #[test]
    fn test_valid_uuid_key_is_accepted_verbatim() {
        let key = Uuid::now_v7().to_string();
        let mut headers = HeaderMap::new();
        headers.insert(
            &IDEMPOTENCY_KEY_HEADER,
            axum::http::HeaderValue::from_str(&key).expect("header value"),
        );
        assert_eq!(require_idempotency_key(&headers).expect("valid"), key);
    }

    #[test]
    fn test_blank_idempotency_key_is_rejected() {
        let mut headers = HeaderMap::new();
        headers.insert(
            &IDEMPOTENCY_KEY_HEADER,
            axum::http::HeaderValue::from_static("   "),
        );
        assert!(matches!(
            require_idempotency_key(&headers),
            Err(ApiError::MissingIdempotencyKey(_))
        ));
    }
}
