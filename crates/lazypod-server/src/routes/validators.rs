// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Input validation helpers for path and query parameters.

use std::sync::OnceLock;

use regex::Regex;

use crate::error::ApiError;

/// Accepted shape for engine resource identifiers and engine names.
///
/// First character must be alphanumeric; the remainder may also contain
/// `.`, `_`, `:`, `-` up to a total length of 128 characters.
pub const RESOURCE_ID_PATTERN: &str = r"^[a-zA-Z0-9][a-zA-Z0-9_.:-]{0,127}$";

/// Maximum accepted `tail` value for log endpoints.
pub const MAX_TAIL: usize = 1_000;

/// Default number of log lines when `tail` is omitted.
pub const DEFAULT_TAIL: usize = 100;

fn id_regex() -> &'static Regex {
    static ID_REGEX: OnceLock<Regex> = OnceLock::new();
    ID_REGEX.get_or_init(|| Regex::new(RESOURCE_ID_PATTERN).expect("static pattern compiles"))
}

/// Validate an engine resource identifier against the safe charset rule.
///
/// # Errors
/// Returns [`ApiError::BadRequest`] when the value is empty, starts with a
/// non-alphanumeric character, contains characters outside the allowed set,
/// or exceeds 128 characters.
pub fn validate_resource_id(value: &str, field: &'static str) -> Result<(), ApiError> {
    if id_regex().is_match(value) {
        return Ok(());
    }
    Err(ApiError::BadRequest(format!(
        "{field} must match {RESOURCE_ID_PATTERN}"
    )))
}

/// Validate an engine name using the same conservative charset as ids.
///
/// # Errors
/// Returns [`ApiError::BadRequest`] for values outside the safe charset.
pub fn validate_engine(value: &str) -> Result<(), ApiError> {
    validate_resource_id(value, "engine")
}

/// Parse a bounded log-tail parameter.
///
/// Values above [`MAX_TAIL`] are clamped down to it.
///
/// # Errors
/// Returns [`ApiError::BadRequest`] when the raw string is not an unsigned
/// integer.
pub fn parse_tail(raw: Option<&str>) -> Result<usize, ApiError> {
    let Some(raw) = raw else {
        return Ok(DEFAULT_TAIL);
    };
    let parsed = raw.parse::<usize>().map_err(|_| {
        ApiError::BadRequest(format!("tail must be a non-negative integer, got {raw:?}"))
    })?;
    Ok(parsed.min(MAX_TAIL))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_ok(value: &str) {
        assert!(
            validate_resource_id(value, "id").is_ok(),
            "expected {value:?} to be valid"
        );
    }

    fn assert_rejected(value: &str) {
        let err = validate_resource_id(value, "id").expect_err("expected rejection");
        assert!(matches!(err, ApiError::BadRequest(_)));
    }

    #[test]
    fn test_accepts_typical_identifiers() {
        assert_ok("c1");
        assert_ok("abc123DEF");
        assert_ok("sha256:4c21acfc632119ed6e0eef12bcb45afaa");
        assert_ok("my-container.name_2:8080");
        assert_ok("podman");
    }

    #[test]
    fn test_rejects_leading_special_characters_and_empty() {
        assert_rejected("");
        assert_rejected(".leading-dot");
        assert_rejected(":leading-colon");
        assert_rejected("-leading-dash");
        assert_rejected("_underscore-first");
    }

    #[test]
    fn test_rejects_disallowed_characters() {
        assert_rejected("has space");
        assert_rejected("slash/inside");
        assert_rejected("query?inject");
        assert_rejected("üñî");
    }

    #[test]
    fn test_enforces_length_boundaries() {
        // 1 leading char + 127 body chars == exactly 128 total: allowed.
        let at_limit = format!("a{}", "b".repeat(127));
        assert_eq!(at_limit.len(), 128);
        assert_ok(&at_limit);

        let over_limit = format!("a{}", "b".repeat(128));
        assert_eq!(over_limit.len(), 129);
        assert_rejected(&over_limit);
    }

    #[test]
    fn test_tail_parsing_defaults_and_clamps() {
        assert!(matches!(parse_tail(None), Ok(100)));
        assert_eq!(parse_tail(Some("42")).expect("valid tail"), 42);
        assert_eq!(parse_tail(Some("9999")).expect("clamped"), MAX_TAIL);
        assert_eq!(parse_tail(Some("0")).expect("zero allowed"), 0);
        assert!(matches!(
            parse_tail(Some("-1")),
            Err(ApiError::BadRequest(_))
        ));
        assert!(matches!(
            parse_tail(Some("abc")),
            Err(ApiError::BadRequest(_))
        ));
    }
}
