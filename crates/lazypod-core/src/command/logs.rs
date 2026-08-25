// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Log snapshot commands for container and pod resources.

use anyhow::{anyhow, Result};

use crate::resource_action::{ResourceKind, ResourceRef};

use super::CommandCtx;

/// Fetch a bounded log snapshot for a container resource.
///
/// The engine call is wrapped in bounded transient retry (see
/// [`super::retry`]); reference validation never retries.
///
/// # Errors
/// Fails if the reference is not container-kind or the engine call fails.
pub async fn container_logs(
    ctx: &CommandCtx,
    reference: &ResourceRef,
    tail: usize,
) -> Result<Vec<String>> {
    if reference.kind != ResourceKind::Container {
        return Err(anyhow!(
            "container_logs requires a container reference, got {}",
            reference.kind.as_str()
        ));
    }
    super::retry::retry_with_backoff(|| {
        ctx.client
            .get_container_logs(&reference.engine, &reference.id, tail)
    })
    .await
}

/// Fetch a bounded log snapshot for a pod resource.
///
/// The engine call is wrapped in bounded transient retry (see
/// [`super::retry`]); reference validation never retries.
///
/// # Errors
/// Fails if the reference is not pod-kind or the engine call fails.
pub async fn pod_logs(
    ctx: &CommandCtx,
    reference: &ResourceRef,
    tail: usize,
) -> Result<Vec<String>> {
    if reference.kind != ResourceKind::Pod {
        return Err(anyhow!(
            "pod_logs requires a pod reference, got {}",
            reference.kind.as_str()
        ));
    }
    super::retry::retry_with_backoff(|| {
        ctx.client
            .get_pod_logs(&reference.engine, &reference.id, tail)
    })
    .await
}
