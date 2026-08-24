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

use crate::error::ApiError;
use crate::state::AppState;

/// Require a valid bearer token before the wrapped handler runs.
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
        .and_then(extract_bearer)
        .ok_or_else(|| ApiError::Unauthorized("missing or malformed bearer token".to_owned()))?;

    if !state.auth().verify(presented) {
        // Deliberately vague: never reveal why verification failed.
        return Err(ApiError::Unauthorized("invalid credentials".to_owned()));
    }

    Ok(next.run(req).await)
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
