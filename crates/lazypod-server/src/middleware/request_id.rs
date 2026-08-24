// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Per-request correlation identifier plumbing.
//!
//! The outermost middleware accepts an inbound `x-request-id` only when it
//! is a syntactically valid `UUIDv7`; otherwise it mints a fresh `UUIDv7`.
//! The identifier is stored in request extensions, mirrored into the
//! tracing span, echoed back on the response, and exposed to error
//! rendering through a task-local so envelopes can reference it.
//!
//! When an inbound `traceparent` header parses as a valid W3C Trace Context
//! field ({version}-{trace-id}-{parent-id}-{flags}), its trace-id is also
//! recorded on the request span and the original header value is echoed on
//! the response so downstream hops keep propagating the same trace. The
//! `x-request-id` remains the canonical correlation identifier regardless.

use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;
use tokio::task_local;
use tracing::Instrument;
use uuid::Uuid;

/// Canonical header used for request correlation.
pub static REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// W3C Trace Context header carrying distributed tracing metadata.
pub static TRACEPARENT_HEADER: HeaderName = HeaderName::from_static("traceparent");

task_local! {
    static CURRENT_REQUEST_ID: String;
}

/// Strongly typed request identifier stored in request extensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestId(pub String);

/// Parsed W3C `traceparent` metadata for one request.
///
/// Field widths follow the specification: a two hex digit version, a 32 hex
/// digit trace id, a 16 hex digit parent span id and two flag hex digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceContext {
    /// Version byte as received; lowercase hex, 2 digits.
    pub version: String,
    /// Remote trace identity; lowercase hex, 32 digits.
    pub trace_id: String,
    /// Caller's span id; lowercase hex, 16 digits.
    pub span_id: String,
    /// Trace flags as two lowercase hex digits (for example `01`).
    pub flags: String,
}

/// True only when `value` parses as a UUID whose version is exactly v7.
#[must_use]
pub fn is_valid_request_id(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|uuid| uuid.get_version_num() == 7)
}

/// True when every character of `value` is an ASCII hex digit.
fn is_hex(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Parse a `traceparent` header into its component fields.
///
/// Returns `None` unless the value has exactly four dash-separated fields
/// with specification-correct widths, hex-only content, a non-`ff` version
/// and a nonzero trace id, per the W3C Trace Context profile.
#[must_use]
pub fn parse_traceparent(value: &str) -> Option<TraceContext> {
    let trimmed = value.trim();
    let mut fields = trimmed.split('-');
    let version = fields.next()?;
    let trace_id = fields.next()?;
    let span_id = fields.next()?;
    let flags = fields.next()?;
    if fields.next().is_some() {
        return None;
    }

    if version.len() != 2 || !is_hex(version) || version.eq_ignore_ascii_case("ff") {
        return None;
    }
    if trace_id.len() != 32 || !is_hex(trace_id) || trace_id.bytes().all(|byte| byte == b'0') {
        return None;
    }
    if span_id.len() != 16 || !is_hex(span_id) {
        return None;
    }
    if flags.len() != 2 || !is_hex(flags) {
        return None;
    }

    Some(TraceContext {
        version: version.to_ascii_lowercase(),
        trace_id: trace_id.to_ascii_lowercase(),
        span_id: span_id.to_ascii_lowercase(),
        flags: flags.to_ascii_lowercase(),
    })
}

/// Request identifier of the in-flight request, when running inside the
/// propagation middleware scope.
#[must_use]
pub fn current_request_id() -> Option<String> {
    CURRENT_REQUEST_ID.try_with(String::clone).ok()
}

/// Outermost middleware: resolve (or mint) the request id, expose it to the
/// handler stack and echo it on every response. A valid inbound
/// `traceparent` additionally feeds the request span's `trace_id` field and
/// is echoed verbatim on the response.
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

    let raw_traceparent = req
        .headers()
        .get(&TRACEPARENT_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let trace = raw_traceparent.and_then(parse_traceparent);

    req.extensions_mut().insert(RequestId(request_id.clone()));

    let span = tracing::info_span!(
        "http",
        request_id = %request_id,
        trace_id = tracing::field::Empty
    );
    if let Some(trace) = &trace {
        span.record("trace_id", trace.trace_id.as_str());
    }

    let scoped = CURRENT_REQUEST_ID.scope(request_id.clone(), async move {
        let mut response = next.run(req).await;
        if let Ok(value) = HeaderValue::from_str(&request_id) {
            response
                .headers_mut()
                .insert(REQUEST_ID_HEADER.clone(), value);
        }
        // Echo the validated trace context so callers can correlate the
        // response with their trace even after proxy rewrites upstream.
        if let Some(trace) = &trace {
            let reconstructed = format!(
                "{}-{}-{}-{}",
                trace.version, trace.trace_id, trace.span_id, trace.flags
            );
            if let Ok(value) = HeaderValue::from_str(&reconstructed) {
                response
                    .headers_mut()
                    .insert(TRACEPARENT_HEADER.clone(), value);
            }
        }
        response
    });

    scoped.instrument(span).await
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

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

    #[test]
    fn test_parses_well_formed_traceparent() {
        let parsed = parse_traceparent(VALID).expect("valid traceparent");
        assert_eq!(parsed.trace_id, "0af7651916cd43dd8448eb211c80319c");
        assert_eq!(parsed.span_id, "b7ad6b7169203331");
        assert_eq!(parsed.flags, "01");
    }

    #[test]
    fn test_accepts_uppercase_and_trims_whitespace() {
        let noisy = format!("  {}  ", VALID.to_uppercase());
        let parsed = parse_traceparent(&noisy).expect("noisy traceparent");
        assert_eq!(parsed.trace_id, "0af7651916cd43dd8448eb211c80319c");
    }

    #[test]
    fn test_rejects_wrong_field_counts() {
        assert!(parse_traceparent("").is_none());
        assert!(parse_traceparent("00-abc").is_none());
        assert!(parse_traceparent("00-aa-bb-cc-dd").is_none(), "5 fields");
    }

    #[test]
    fn test_rejects_wrong_widths() {
        assert!(
            parse_traceparent("0-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01").is_none()
        );
        assert!(
            parse_traceparent("00-0af7651916cd43dd8448eb211c80319-b7ad6b7169203331-01").is_none(),
            "31 digit trace id"
        );
        assert!(
            parse_traceparent("00-0af7651916cd43dd8448eb211c80319c-b7ad6b71692033-01").is_none(),
            "15 digit span id"
        );
        assert!(
            parse_traceparent("00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-0101")
                .is_none(),
            "3 digit flags"
        );
    }

    #[test]
    fn test_rejects_non_hex_content() {
        assert!(
            parse_traceparent("00-zz07651916cd43dd8448eb211c80319c-b7ad6b7169203331-01").is_none()
        );
        assert!(
            parse_traceparent("gg-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01").is_none()
        );
    }

    #[test]
    fn test_rejects_reserved_version_and_zero_trace_id() {
        assert!(
            parse_traceparent("ff-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01").is_none(),
            "version ff is forbidden"
        );
        assert!(
            parse_traceparent("00-00000000000000000000000000000000-b7ad6b7169203331-01").is_none(),
            "all-zero trace id is forbidden"
        );
    }
}
