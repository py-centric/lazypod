// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Per-request correlation identifier plumbing.
//!
//! The outermost middleware accepts an inbound `x-request-id` only when it is
//! a syntactically valid `UUIDv7`; otherwise it mints a fresh `UUIDv7`. The
//! identifier is stored in request extensions, mirrored into the tracing span,
//! echoed back on the response, and exposed to error rendering through a
//! task-local so envelopes can reference it.

use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;
use tokio::task_local;
use tracing::Instrument;
use uuid::Uuid;

/// Canonical header used for request correlation.
pub static REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

task_local! {
    static CURRENT_REQUEST_ID: String;
}

/// Strongly typed request identifier stored in request extensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestId(pub String);

/// True only when `value` parses as a UUID whose version is exactly v7.
#[must_use]
pub fn is_valid_request_id(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|uuid| uuid.get_version_num() == 7)
}

/// Request identifier of the in-flight request, when running inside the
/// propagation middleware scope.
#[must_use]
pub fn current_request_id() -> Option<String> {
    CURRENT_REQUEST_ID.try_with(String::clone).ok()
}

/// Outermost middleware: resolve (or mint) the request id, expose it to the
/// handler stack and echo it on every response.
///
/// # Errors
/// Never fails; all outcomes produce a response.
pub async fn propagate(mut req: Request, next: Next) -> Response {
    let inbound = req
        .headers()
        .get(&REQUEST_ID_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| is_valid_request_id(value));

    let request_id = inbound.map_or_else(
        || Uuid::now_v7().to_string(),
        std::borrow::ToOwned::to_owned,
    );

    req.extensions_mut().insert(RequestId(request_id.clone()));

    let span = tracing::info_span!("http", request_id = %request_id);

    let scoped = CURRENT_REQUEST_ID.scope(request_id.clone(), async move {
        let mut response = next.run(req).await;
        if let Ok(value) = HeaderValue::from_str(&request_id) {
            response
                .headers_mut()
                .insert(REQUEST_ID_HEADER.clone(), value);
        }
        response
    });

    scoped.instrument(span).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_accepts_uuid_v7_only() {
        let v7 = Uuid::now_v7().to_string();
        assert!(is_valid_request_id(&v7));
    }

    #[test]
    fn test_rejects_other_uuid_versions() {
        let v4 = uuid::Uuid::new_v4().to_string();
        assert!(!is_valid_request_id(&v4));
    }

    #[test]
    fn test_rejects_garbage_and_empty() {
        assert!(!is_valid_request_id(""));
        assert!(!is_valid_request_id("not-a-uuid"));
        assert!(!is_valid_request_id("018f0000-0000-7000-8000-00000000000g"));
    }
}
