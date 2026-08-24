// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Pagination envelope and list-query parsing shared by collection
//! endpoints.

use serde::Serialize;

use crate::error::ApiError;

/// Page size applied when `limit` is omitted.
pub const DEFAULT_LIMIT: usize = 100;

/// Hard ceiling for page sizes; larger requests are clamped to this.
pub const MAX_LIMIT: usize = 500;

/// Uniform pagination envelope for collection endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Paged<T> {
    pub items: Vec<T>,
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
}

impl<T> Paged<T> {
    /// Slice `items` into a page starting at `offset` with at most `limit`
    /// entries; `total` reflects the collection size before slicing.
    #[must_use]
    pub fn new(items: Vec<T>, offset: usize, limit: usize) -> Self {
        let total = items.len();
        let sliced: Vec<T> = items.into_iter().skip(offset).take(limit).collect();
        Self {
            items: sliced,
            total,
            offset,
            limit,
        }
    }
}

/// Resolved list-query parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListParams {
    pub offset: usize,
    pub limit: usize,
    /// Restrict results to these engines; empty means every configured one.
    pub engines: Vec<String>,
}

impl ListParams {
    /// Parse raw query pairs (`offset`, `limit`, `engine`).
    ///
    /// `engine` may repeat and/or carry comma-separated values. Unknown keys
    /// are ignored. Duplicate scalar keys: last occurrence wins.
    ///
    /// # Errors
    /// Returns [`ApiError::BadRequest`] on non-integer numeric values or a
    /// zero `limit`.
    pub fn from_pairs(pairs: &[(String, String)]) -> Result<Self, ApiError> {
        let mut params = Self {
            offset: 0,
            limit: DEFAULT_LIMIT,
            engines: Vec::new(),
        };

        for (key, value) in pairs {
            match key.as_str() {
                "offset" => params.offset = parse_index(value, "offset")?,
                "limit" => {
                    let requested = parse_index(value, "limit")?;
                    if requested == 0 {
                        return Err(ApiError::BadRequest("limit must be at least 1".to_owned()));
                    }
                    params.limit = requested.min(MAX_LIMIT);
                }
                "engine" => {
                    params.engines.extend(
                        value
                            .split(',')
                            .map(str::trim)
                            .filter(|entry| !entry.is_empty())
                            .map(String::from),
                    );
                }
                // Unknown parameters are ignored for forward compatibility.
                _ => {}
            }
        }

        Ok(params)
    }
}

fn parse_index(raw: &str, field: &'static str) -> Result<usize, ApiError> {
    raw.parse::<usize>().map_err(|_| {
        ApiError::BadRequest(format!(
            "{field} must be a non-negative integer, got {raw:?}"
        ))
    })
}

/// Deserialize a raw query string into ordered key/value pairs.
///
/// # Errors
/// Returns [`ApiError::BadRequest`] when the query string is malformed.
pub fn query_pairs(raw: Option<String>) -> Result<Vec<(String, String)>, ApiError> {
    let Some(raw) = raw else {
        return Ok(Vec::new());
    };
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    serde_urlencoded::from_str::<Vec<(String, String)>>(&raw)
        .map_err(|e| ApiError::BadRequest(format!("malformed query string: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn test_defaults_when_query_absent() {
        let params = ListParams::from_pairs(&query_pairs(None).expect("no query")).expect("params");
        assert_eq!(params.offset, 0);
        assert_eq!(params.limit, DEFAULT_LIMIT);
        assert!(params.engines.is_empty());

        let empty =
            ListParams::from_pairs(&query_pairs(Some(String::new())).expect("empty")).expect("p");
        assert_eq!(empty.limit, DEFAULT_LIMIT);
    }

    #[test]
    fn test_limit_clamped_to_maximum() {
        let params = ListParams::from_pairs(&pairs(&[("limit", "9999")])).expect("params");
        assert_eq!(params.limit, MAX_LIMIT);
    }

    #[test]
    fn test_zero_and_negative_and_non_numeric_rejected() {
        assert!(ListParams::from_pairs(&pairs(&[("limit", "0")])).is_err());
        assert!(ListParams::from_pairs(&pairs(&[("offset", "-5")])).is_err());
        assert!(ListParams::from_pairs(&pairs(&[("offset", "abc")])).is_err());
        assert!(ListParams::from_pairs(&pairs(&[("limit", "1.5")])).is_err());
    }

    #[test]
    fn test_engine_filter_accepts_repeated_and_csv_values() {
        let params = ListParams::from_pairs(&pairs(&[
            ("engine", "podman,docker"),
            ("engine", "podman-desktop"),
            ("offset", "10"),
            ("unknown", "ignored"),
        ]))
        .expect("params");
        assert_eq!(
            params.engines,
            vec!["podman", "docker", "podman-desktop"]
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>()
        );
        assert_eq!(params.offset, 10);
    }

    #[test]
    fn test_paged_slicing_and_totals() {
        let items: Vec<u32> = (0..10).collect();

        let first = Paged::new(items.clone(), 0, 4);
        assert_eq!(first.total, 10);
        assert_eq!(first.items, vec![0, 1, 2, 3]);
        assert_eq!(first.limit, 4);

        let tail_page = Paged::new(items.clone(), 8, 4);
        assert_eq!(tail_page.items, vec![8, 9]);

        let beyond = Paged::new(items.clone(), 50, 4);
        assert!(beyond.items.is_empty());
        assert_eq!(beyond.total, 10);

        let _drained = Paged::new(Vec::<u32>::new(), 0, 100);
    }

    #[test]
    fn test_unknown_keys_and_lenient_escapes_are_ignored() {
        // The urlencoded parser is deliberately lenient about invalid
        // percent escapes; such keys flow through as opaque names and are
        // skipped by ListParams for forward compatibility.
        let parsed = query_pairs(Some("%zz=1".to_owned())).expect("lenient parse");
        let params = ListParams::from_pairs(&parsed).expect("params from odd key");
        assert_eq!(params.limit, DEFAULT_LIMIT);
    }
}
