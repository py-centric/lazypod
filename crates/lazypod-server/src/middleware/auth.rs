// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Bearer-token authentication gate.
//!
//! Mounted exclusively around the `/api/v1` nest so public endpoints
//! (`/healthz`, `/version`) stay open while every API surface fails closed:
//! any request lacking a valid `Authorization: Bearer <token>` credential is
//! rejected with a 401 envelope before reaching a handler.
//!
//! Verification is throttled: peers with repeated failures are locked out
//! without paying the Argon2id cost, and concurrent verifications are
//! bounded so the 64 MiB memory-hard hash cannot be used as an amplifier.

use axum::extract::{ConnectInfo, Request, State};
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;
use std::net::SocketAddr;

use crate::audit::types::{AuditEvent, AuditRecord};
use crate::error::ApiError;
use crate::middleware::request_id::RequestId;
use crate::ratelimit::LockState;
use crate::state::AppState;

/// Require a valid bearer token before the wrapped handler runs.
///
/// Every outcome is mirrored to the audit pipeline best-effort; the
/// request id is inherited from the outermost middleware so audit lines
/// correlate with responses and WS frames.
///
/// # Errors
/// Returns [`ApiError::Unauthorized`] when the credential is absent,
/// malformed or rejected, and [`ApiError::Locked`] while the peer is
/// serving a lockout window.
pub async fn require_bearer(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let peer = client_ip(&req);
    let presented = req
        .headers()
        .get(&AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(extract_bearer);

    if presented.is_none() {
        emit_auth_event(&state, &req, &peer, "missing_or_malformed");
        return Err(ApiError::Unauthorized(
            "missing or malformed bearer token".to_owned(),
        ));
    }

    // Lockout short-circuit: no Argon2id work for locked peers.
    let (lock_state, lifted) = state.rate_limiter().state(&peer);
    if lifted {
        state
            .audit()
            .emit_best_effort(lock_event("ip", &peer, "lifted"));
    }
    if let LockState::Locked { remaining } = lock_state {
        tracing::warn!(target: "auth", peer = %peer, remaining_secs = remaining.as_secs(), "locked peer rejected");
        record_failure_metric("locked");
        emit_auth_reason(&state, &req, &peer, "locked");
        return Err(ApiError::Locked);
    }

    // Bound concurrent memory-hard verifications; verify off the async
    // workers so a burst cannot stall the runtime.
    let _permit = state.acquire_verify_permit().await;
    let verifier_token = presented.unwrap_or_default().to_owned();
    let verifier = state.auth().clone_handle();
    let ok = tokio::task::spawn_blocking(move || verifier.verify(&verifier_token))
        .await
        .unwrap_or(false);

    if ok {
        state.rate_limiter().record_success(&peer);
        emit_auth_event(&state, &req, &peer, "ok");
        return Ok(next.run(req).await);
    }

    let engaged_new_lock = state.rate_limiter().record_failure(&peer);
    if engaged_new_lock {
        state
            .audit()
            .emit_best_effort(lock_event("ip", &peer, "applied"));
    }
    record_failure_metric("bad_token");
    emit_auth_reason(&state, &req, &peer, "bad_token");
    Err(ApiError::Unauthorized("invalid credentials".to_owned()))
}

fn lock_event(scope: &str, key: &str, phase: &str) -> AuditRecord {
    let event = if phase == "applied" {
        AuditEvent::LockoutApplied {
            scope: scope.to_owned(),
            key: key.to_owned(),
        }
    } else {
        AuditEvent::LockoutLifted {
            scope: scope.to_owned(),
            key: key.to_owned(),
        }
    };
    AuditRecord::system_event(
        if phase == "applied" {
            "denied"
        } else {
            "success"
        },
        event,
    )
}

fn emit_auth_event(state: &AppState, req: &Request, peer: &str, reason: &str) {
    emit_auth_reason(state, req, peer, reason);
}

fn emit_auth_reason(state: &AppState, req: &Request, peer: &str, reason: &str) {
    let event = if reason == "ok" {
        AuditEvent::AuthSuccess {
            actor: "api-token".to_owned(),
            auth_mode: "argon2id".to_owned(),
        }
    } else {
        AuditEvent::AuthFailure {
            actor: Some("unknown".to_owned()),
            reason: reason.to_owned(),
        }
    };
    let request_id = req
        .extensions()
        .get::<RequestId>()
        .map(|id| id.0.clone())
        .unwrap_or_default();
    let record = AuditRecord::pending(
        request_id.parse().unwrap_or_else(|_| uuid::Uuid::now_v7()),
        "api-token",
        peer.to_owned(),
        if reason == "ok" { "success" } else { "denied" },
        event,
    );
    state.audit().emit_best_effort(record);
}

fn record_failure_metric(reason: &str) {
    crate::metrics::record_auth_failure(reason);
}

fn client_ip(req: &Request) -> String {
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map_or_else(|| "unknown".to_owned(), |info| info.0.ip().to_string())
}

/// Split an `Authorization` header into its bearer token.
///
/// Accepts any capitalization of the `bearer` scheme per RFC 9110 and
/// tolerates surrounding whitespace around the token itself.
fn extract_bearer(header_value: &str) -> Option<&str> {
    let (scheme, token) = header_value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    (!token.is_empty()).then_some(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extracts_token_from_well_formed_header() {
        assert_eq!(extract_bearer("Bearer secret"), Some("secret"));
        assert_eq!(extract_bearer("bearer secret"), Some("secret"));
        assert_eq!(extract_bearer("BEARER secret"), Some("secret"));
    }

    #[test]
    fn test_tolerates_padding_around_token() {
        assert_eq!(extract_bearer("Bearer   spaced  "), Some("spaced"));
    }
}
