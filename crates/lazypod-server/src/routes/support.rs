// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Plumbing shared by API v1 handlers: engine-call timeouts, engine
//! scoping, and resource-reference construction.

use std::borrow::Cow;
use std::collections::HashSet;
use std::time::Duration;

use lazypod_core::command::CommandCtx;
use lazypod_core::models::{Container, Image, Network, Pod, Volume};
use lazypod_core::resource_action::ResourceKind;
use lazypod_core::ResourceRef;

use crate::error::ApiError;

use super::pagination::ListParams;
use super::validators;

/// Wall-clock ceiling applied to every engine-backed request.
///
/// Core read budgets top out at 10s per call; 30s leaves ample headroom
/// before surfacing [`ApiError::UpstreamTimeout`].
pub const ENGINE_CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Await a core command under the server timeout budget.
///
/// # Errors
/// Elapsed budgets map to [`ApiError::UpstreamTimeout`]; engine failures
/// map to [`ApiError::Engine`] carrying the flattened anyhow cause chain.
pub async fn run_engine<T>(
    fut: impl Future<Output = anyhow::Result<T>> + Send,
) -> Result<T, ApiError> {
    match tokio::time::timeout(ENGINE_CALL_TIMEOUT, fut).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(err)) => {
            let chain = err
                .chain()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(": ");
            Err(ApiError::Engine(chain))
        }
        Err(_) => Err(ApiError::UpstreamTimeout(
            "engine call exceeded its time budget".to_owned(),
        )),
    }
}

use std::future::Future;

/// Effective engine scope for a request: the explicit filter when present,
/// otherwise every engine configured at startup.
///
/// Explicit filters are intersected with the startup-detected allowlist:
/// an unknown value would otherwise flow into `Command::new(<engine>)` in
/// the core engine layer, turning a query parameter into arbitrary binary
/// execution. Unknown engines are rejected by the caller via
/// [`unknown_engine_filter`].
#[must_use]
pub fn engine_scope<'a>(ctx: &'a CommandCtx, params: &'a ListParams) -> Cow<'a, [String]> {
    if params.engines.is_empty() {
        Cow::Borrowed(&ctx.engines)
    } else {
        Cow::Owned(
            params
                .engines
                .iter()
                .filter(|engine| ctx.engines.contains(engine))
                .cloned()
                .collect(),
        )
    }
}

/// Reject requested engine filters that are not in the startup allowlist.
///
/// # Errors
/// Returns [`ApiError::BadRequest`] naming the offending value.
pub fn validate_engine_filters(ctx: &CommandCtx, params: &ListParams) -> Result<(), ApiError> {
    for engine in &params.engines {
        if !ctx.engines.contains(engine) {
            return Err(ApiError::BadRequest(format!(
                "unknown engine '{engine}'; configured engines: {}",
                ctx.engines.join(", ")
            )));
        }
    }
    Ok(())
}

/// Resources carry their originating engine for attribution.
pub trait HasEngine {
    fn engine_of(&self) -> &str;
}

macro_rules! impl_has_engine {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl HasEngine for $ty {
                fn engine_of(&self) -> &str {
                    &self.engine
                }
            }
        )+
    };
}

impl_has_engine!(Container, Image, Volume, Network, Pod);

/// Retain only resources attributed to one of the requested engines.
#[must_use]
pub fn filter_by_engines<T: HasEngine>(items: Vec<T>, params: &ListParams) -> Vec<T> {
    if params.engines.is_empty() {
        return items;
    }
    let scope: HashSet<&str> = params.engines.iter().map(String::as_str).collect();
    items
        .into_iter()
        .filter(|item| scope.contains(item.engine_of()))
        .collect()
}

/// First value bound to `key` in parsed query pairs.
#[must_use]
pub fn param_value<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

/// Extract and validate the mandatory `engine` query parameter.
///
/// # Errors
/// Returns [`ApiError::BadRequest`] when missing, blank, or outside the
/// safe charset.
pub fn require_engine_param(pairs: &[(String, String)]) -> Result<String, ApiError> {
    let value = param_value(pairs, "engine")
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .ok_or_else(|| ApiError::BadRequest("engine query parameter is required".to_owned()))?;
    validators::validate_engine(value)?;
    Ok(value.to_owned())
}

/// Build a fully validated [`ResourceRef`] from a path id plus query pairs.
///
/// # Errors
/// Returns [`ApiError::BadRequest`] when either the id or engine fails
/// validation.
pub fn resource_ref(
    kind: ResourceKind,
    id: &str,
    pairs: &[(String, String)],
) -> Result<ResourceRef, ApiError> {
    validators::validate_resource_id(id, "id")?;
    let engine = require_engine_param(pairs)?;
    Ok(ResourceRef {
        kind,
        engine,
        id: id.to_owned(),
    })
}
