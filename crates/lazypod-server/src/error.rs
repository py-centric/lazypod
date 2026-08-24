// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! API error taxonomy and its wire representation.
//!
//! Every failure is rendered as an RFC 7807 `application/problem+json`
//! document: `{type, title, status, detail}` plus the extension members
//! `code` (stable machine-readable class), `request_id` (correlation id)
//! and a deprecated `message` alias of `detail` kept for clients predating
//! the RFC 7807 migration. The blanket type `about:blank` signals that the
//! HTTP status code carries the authoritative meaning; no per-error-type
//! URIs are minted.

use std::borrow::Cow;

use anyhow::Error as AnyError;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use thiserror::Error;

use crate::middleware::current_request_id;

/// Content type mandated by RFC 9457/7807 for problem documents.
pub const PROBLEM_CONTENT_TYPE: &str = "application/problem+json";

/// Blank problem type: the HTTP status carries the semantics.
const PROBLEM_TYPE_BLANK: &str = "about:blank";

/// Errors surfaced by API handlers.
#[derive(Debug, Error)]
pub enum ApiError {
    /// Referenced resource does not exist.
    #[error("{0}")]
    NotFound(String),
    /// Client sent something malformed or out of range.
    #[error("{0}")]
    BadRequest(String),
    /// Missing, malformed or rejected bearer credentials.
    #[error("{0}")]
    Unauthorized(String),
    /// Peer is locked out after repeated authentication failures.
    #[error("too many authentication failures; retry later")]
    Locked,
    /// Mutation arrived without a UUID-formatted `Idempotency-Key`.
    #[error("{0}")]
    MissingIdempotencyKey(String),
    /// A mutation with this `Idempotency-Key` was already admitted.
    #[error("{0}")]
    IdempotencyConflict(String),
    /// Engine interaction exceeded its time budget.
    #[error("upstream engine timed out: {0}")]
    UpstreamTimeout(String),
    /// The container engine rejected or failed the operation.
    #[error("engine error: {0}")]
    Engine(String),
    /// Unexpected server-side failure; details are logged, never returned.
    #[error("{0}")]
    Internal(String),
}

impl ApiError {
    /// HTTP status paired with this error class.
    #[must_use]
    pub fn status(&self) -> StatusCode {
        match self {
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::BadRequest(_) | Self::MissingIdempotencyKey(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) | Self::Locked => StatusCode::UNAUTHORIZED,
            Self::IdempotencyConflict(_) => StatusCode::CONFLICT,
            Self::UpstreamTimeout(_) => StatusCode::GATEWAY_TIMEOUT,
            Self::Engine(_) => StatusCode::BAD_GATEWAY,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Stable machine-readable code embedded as a problem extension member.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::BadRequest(_) => "bad_request",
            Self::Unauthorized(_) => "unauthorized",
            Self::Locked => "locked",
            Self::MissingIdempotencyKey(_) => "missing_idempotency_key",
            Self::IdempotencyConflict(_) => "idempotency_conflict",
            Self::UpstreamTimeout(_) => "upstream_timeout",
            Self::Engine(_) => "engine_error",
            Self::Internal(_) => "internal_error",
        }
    }

    /// Build an [`ApiError::Internal`] capturing the full `anyhow` cause
    /// chain for structured logging.
    #[must_use]
    pub fn internal_chain(err: &AnyError) -> Self {
        let chain = err
            .chain()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(": ");
        Self::Internal(chain)
    }

    fn log(&self) {
        let code = self.code();
        match self {
            Self::Internal(chain) => {
                tracing::error!(error.code = code, error.chain = %chain, "request failed");
            }
            Self::Engine(msg) | Self::UpstreamTimeout(msg) => {
                tracing::warn!(error.code = code, message = %msg, "upstream failure");
            }
            Self::NotFound(msg) | Self::BadRequest(msg) => {
                tracing::debug!(error.code = code, message = %msg, "rejected request");
            }
            Self::Unauthorized(msg) => {
                tracing::debug!(error.code = code, message = %msg, "authentication failed");
            }
            Self::MissingIdempotencyKey(msg) | Self::IdempotencyConflict(msg) => {
                tracing::debug!(error.code = code, message = %msg, "idempotency guard tripped");
            }
            Self::Locked => {
                tracing::warn!(error.code = code, "authentication locked out");
            }
        }
    }

    fn client_message(&self) -> Cow<'_, str> {
        match self {
            // Opaque on purpose: internal chains may contain filesystem paths.
            Self::Internal(_) => Cow::Borrowed("internal server error"),
            Self::NotFound(msg)
            | Self::BadRequest(msg)
            | Self::Unauthorized(msg)
            | Self::MissingIdempotencyKey(msg)
            | Self::IdempotencyConflict(msg)
            | Self::UpstreamTimeout(msg)
            | Self::Engine(msg) => Cow::Borrowed(msg),
            // Fixed copy: never reflect attacker-controlled detail.
            Self::Locked => Cow::Borrowed("too many authentication failures; retry later"),
        }
    }

    /// Render this error as an RFC 7807 problem document.
    #[must_use]
    pub fn problem(&self) -> ProblemDetails<'static> {
        ProblemDetails::new(
            self.status(),
            self.code(),
            self.client_message().into_owned(),
        )
        .with_request_id(current_request_id())
    }
}

/// RFC 9457 (formerly 7807) problem details document.
///
/// Core members (`type`, `title`, `status`, `detail`) follow the spec;
/// `code`, `request_id` and `message` are extension members. `message`
/// mirrors `detail` purely as a deprecation-shim for clients built before
/// the problem+json migration; new consumers MUST read `detail`.
#[derive(Debug, Serialize)]
pub struct ProblemDetails<'a> {
    /// URI reference identifying the problem class; always `about:blank`.
    #[serde(rename = "type")]
    pub problem_type: Cow<'a, str>,
    /// Short human-readable summary matching the status reason phrase.
    pub title: Cow<'a, str>,
    /// HTTP status echoed into the body for non-HTTP transport visibility.
    pub status: u16,
    /// Human-readable explanation specific to this occurrence.
    pub detail: Cow<'a, str>,
    /// Extension member: stable machine-readable error class.
    pub code: &'a str,
    /// Extension member: request correlation id, when one was resolved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<Cow<'a, str>>,
    /// Deprecated alias of `detail`; retained for legacy clients only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Cow<'a, str>>,
}

impl<'a> ProblemDetails<'a> {
    /// Compose a problem document without a correlation id.
    ///
    /// The `message` compat alias starts mirroring `detail`; chain
    /// [`ProblemDetails::with_request_id`] to attach correlation data.
    #[must_use]
    pub fn new(status: StatusCode, code: &'a str, detail: impl Into<Cow<'a, str>>) -> Self {
        let title = status.canonical_reason().unwrap_or("error");
        let detail = detail.into();
        Self {
            problem_type: Cow::Borrowed(PROBLEM_TYPE_BLANK),
            title: Cow::Borrowed(title),
            status: status.as_u16(),
            detail,
            code,
            request_id: None,
            message: None,
        }
    }

    /// Attach the request correlation id when one was resolved and make
    /// sure the deprecated `message` alias mirrors `detail` either way.
    #[must_use]
    pub fn with_request_id(mut self, request_id: Option<String>) -> Self {
        self.mirror_message_alias();
        if let Some(request_id) = request_id {
            self.request_id = Some(Cow::Owned(request_id));
        }
        self
    }

    /// Stamp the `message` compat alias so it mirrors `detail`.
    ///
    /// Called by every problem-document producer; safe to call repeatedly
    /// because an existing alias is preserved.
    pub fn mirror_message_alias(&mut self) {
        let detail = self.detail.clone();
        self.message.get_or_insert(detail);
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        self.log();
        let mut response = (self.status(), Json(self.problem())).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static(PROBLEM_CONTENT_TYPE),
        );
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_and_code_mapping() {
        assert_eq!(
            ApiError::NotFound("x".into()).status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            ApiError::BadRequest("x".into()).status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ApiError::Unauthorized("x".into()).status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            ApiError::UpstreamTimeout("x".into()).status(),
            StatusCode::GATEWAY_TIMEOUT
        );
        assert_eq!(
            ApiError::Engine("x".into()).status(),
            StatusCode::BAD_GATEWAY
        );
        assert_eq!(
            ApiError::Internal("x".into()).status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );

        assert_eq!(ApiError::NotFound("x".into()).code(), "not_found");
        assert_eq!(ApiError::Engine("x".into()).code(), "engine_error");
        assert_eq!(ApiError::Internal("x".into()).code(), "internal_error");
        assert_eq!(
            ApiError::MissingIdempotencyKey("x".into()).status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            ApiError::MissingIdempotencyKey("x".into()).code(),
            "missing_idempotency_key"
        );
        assert_eq!(
            ApiError::IdempotencyConflict("x".into()).status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            ApiError::IdempotencyConflict("x".into()).code(),
            "idempotency_conflict"
        );
    }

    #[test]
    fn test_internal_chain_flattens_causes() {
        let err = AnyError::new(std::io::Error::other("disk gone")).context("snapshot failed");
        let api_err = ApiError::internal_chain(&err);
        let ApiError::Internal(chain) = api_err else {
            panic!("expected Internal variant");
        };
        assert_eq!(chain, "snapshot failed: disk gone");
    }

    #[test]
    fn test_problem_document_carries_rfc7807_members() {
        let problem = ApiError::NotFound("missing thing".to_owned()).problem();
        let json = serde_json::to_value(&problem).expect("serialize");

        assert_eq!(json["type"], "about:blank");
        assert_eq!(json["title"], "Not Found");
        assert_eq!(json["status"], 404);
        assert_eq!(json["detail"], "missing thing");
        assert_eq!(
            json["message"], "missing thing",
            "compat alias mirrors detail"
        );
        assert_eq!(json["code"], "not_found", "machine code stays an extension");
        assert!(
            json.get("request_id").is_none(),
            "no correlation id outside middleware scope"
        );
    }

    #[test]
    fn test_problem_document_attaches_request_id() {
        let problem =
            ProblemDetails::new(StatusCode::CONFLICT, "idempotency_conflict", "replay seen")
                .with_request_id(Some("018f0000-0000-7000-8000-000000000001".to_owned()));
        let json = serde_json::to_value(&problem).expect("serialize");
        assert_eq!(json["request_id"], "018f0000-0000-7000-8000-000000000001");
        assert_eq!(json["title"], "Conflict");
    }

    #[test]
    fn test_into_response_sets_problem_content_type() {
        let response = ApiError::BadRequest("nope".to_owned()).into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some(PROBLEM_CONTENT_TYPE),
            "failures must render application/problem+json"
        );
    }

    #[test]
    fn test_locked_error_uses_fixed_copy_and_title() {
        let problem = ApiError::Locked.problem();
        assert_eq!(problem.title, "Unauthorized", "locked stays a 401 class");
        assert_eq!(
            problem.detail,
            "too many authentication failures; retry later"
        );
    }
}
