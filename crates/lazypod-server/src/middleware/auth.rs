// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Bearer-token authentication gate.
//!
//! Mounted exclusively around the `/api/v1` nest so public endpoints
//! (`/healthz`, `/version`) stay open while every API surface fails closed:
//! any request lacking a valid `Authorization: Bearer <token>` credential is
//! rejected with a 401 envelope before reaching a handler.

use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;

use crate::audit::types::{AuditEvent, AuditRecord};
use crate::error::ApiError;
use crate::middleware::request_id::RequestId;
use crate::state::AppState;

/// Require a valid bearer token before the wrapped handler runs.
///
/// Every outcome is mirrored to the audit pipeline best-effort; the
/// request id is inherited from the outermost middleware so audit lines
/// correlate with responses and WS frames.
///
/// # Errors
/// Returns [`ApiError::Unauthorized`] when the credential is absent,
/// malformed or rejected by the Argon2id verifier.
pub async fn require_bearer(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let presented = req
        .headers()
        .get(&AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(extract_bearer);

    if presented.is_none() {
        emit_auth_event(&state, &req, "missing_or_malformed");
        return Err(ApiError::Unauthorized(
            "missing or malformed bearer token".to_owned(),
        ));
    }

    if !state.auth().verify(presented.unwrap_or_default()) {
        // Deliberately vague to clients; the audit trail keeps the detail.
        emit_auth_event(&state, &req, "bad_token");
        return Err(ApiError::Unauthorized("invalid credentials".to_owned()));
    }

    emit_auth_event(&state, &req, "ok");
    Ok(next.run(req).await)
}

fn emit_auth_event(state: &AppState, req: &Request, reason: &str) {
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
    if reason != "ok" {
        crate::metrics::record_auth_failure(reason);
    }
    let request_id = req
        .extensions()
        .get::<RequestId>()
        .map(|id| id.0.clone())
        .unwrap_or_default();
    let record = AuditRecord::pending(
        request_id.parse().unwrap_or_else(|_| uuid::Uuid::now_v7()),
        "api-token",
        client_ip(req),
        if reason == "ok" { "success" } else { "denied" },
        event,
    );
    state.audit().emit_best_effort(record);
}

fn client_ip(req: &Request) -> String {
    req.extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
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

    #[test]
    fn test_rejects_wrong_scheme_and_malformed_values() {
        assert_eq!(extract_bearer("Basic dXNlcjpwYXNz"), None);
        assert_eq!(extract_bearer("Bearer"), None);
        assert_eq!(extract_bearer(""), None);
        assert_eq!(extract_bearer("Bearer "), None);
        assert_eq!(extract_bearer("Bearer    "), None);
    }
}
