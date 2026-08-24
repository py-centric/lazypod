// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Fail-closed gate for mutating requests during audit outages.
//!
//! Mounted inside the `/api/v1` nest directly beneath the bearer-auth
//! layer: any mutating verb (POST, PUT, PATCH, DELETE) is rejected with
//! `503 audit_unavailable` before reaching a handler whenever the audit
//! pipeline cannot guarantee persistence. Read paths stay available so
//! operators can diagnose the outage.

use axum::extract::{Request, State};
use axum::http::{header, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use crate::audit::sink::SinkHealth;
use crate::state::AppState;

/// HTTP verbs capable of mutating server-side container state.
const MUTATING_METHODS: [Method; 4] = [Method::POST, Method::PUT, Method::PATCH, Method::DELETE];

/// Seconds clients should wait before retrying a gated mutation.
const RETRY_AFTER_SECS: u32 = 5;

/// True when the verb can mutate state and therefore depends on auditing.
#[must_use]
pub fn is_mutating_method(method: &Method) -> bool {
    MUTATING_METHODS.contains(method)
}

/// Wire shape for the rejection envelope.
#[derive(Debug, Serialize)]
struct AuditUnavailableBody<'a> {
    error: &'static str,
    request_id: Option<&'a str>,
}

/// Reject mutations before handlers when the audit pipeline is degraded.
///
/// # Errors
/// Never fails; every outcome produces a response.
pub async fn enforce_audit_gate(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    if !is_mutating_method(req.method()) {
        return next.run(req).await;
    }

    if state.audit().health() == SinkHealth::Healthy {
        return next.run(req).await;
    }

    tracing::warn!(
        target: "audit_gate",
        method = %req.method(),
        path = %req.uri().path(),
        "mutation rejected because the audit pipeline is not healthy"
    );

    let request_id = crate::middleware::current_request_id();
    let body = AuditUnavailableBody {
        error: "audit_unavailable",
        request_id: request_id.as_deref(),
    };

    (
        StatusCode::SERVICE_UNAVAILABLE,
        [(header::RETRY_AFTER, RETRY_AFTER_SECS.to_string().as_str())],
        Json(body),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mutating_method_classification() {
        assert!(is_mutating_method(&Method::POST));
        assert!(is_mutating_method(&Method::PUT));
        assert!(is_mutating_method(&Method::PATCH));
        assert!(is_mutating_method(&Method::DELETE));
    }

    #[test]
    fn test_read_methods_are_never_gated() {
        assert!(!is_mutating_method(&Method::GET));
        assert!(!is_mutating_method(&Method::HEAD));
        assert!(!is_mutating_method(&Method::OPTIONS));
    }

    #[test]
    fn test_retry_after_is_five_seconds() {
        assert_eq!(RETRY_AFTER_SECS, 5);
    }
}
