// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! API error taxonomy and its wire representation.
//!
//! Every failure is rendered as a single JSON envelope
//! `{code, message, request_id}` so clients can branch on stable `code`
//! values while operators correlate via the echoed request id.

use std::borrow::Cow;

use anyhow::Error as AnyError;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use thiserror::Error;

use crate::middleware::current_request_id;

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
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) | Self::Locked => StatusCode::UNAUTHORIZED,
            Self::UpstreamTimeout(_) => StatusCode::GATEWAY_TIMEOUT,
            Self::Engine(_) => StatusCode::BAD_GATEWAY,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Stable machine-readable code embedded in the envelope.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::BadRequest(_) => "bad_request",
            Self::Unauthorized(_) => "unauthorized",
            Self::Locked => "locked",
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
            | Self::UpstreamTimeout(msg)
            | Self::Engine(msg) => Cow::Borrowed(msg),
            // Fixed copy: never reflect attacker-controlled detail.
            Self::Locked => Cow::Borrowed("too many authentication failures; retry later"),
        }
    }
}

/// Uniform JSON body describing any failed request.
#[derive(Debug, Serialize)]
pub struct ErrorEnvelope<'a> {
    pub code: &'a str,
    pub message: Cow<'a, str>,
    pub request_id: Option<Cow<'a, str>>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        self.log();
        let envelope = ErrorEnvelope {
            code: self.code(),
            message: self.client_message(),
            request_id: current_request_id().map(Cow::Owned),
        };
        (self.status(), Json(envelope)).into_response()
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
}
