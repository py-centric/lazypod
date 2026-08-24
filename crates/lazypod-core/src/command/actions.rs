// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Mutation and single-resource commands: inspect, history, search, and
//! typed resource actions.

use anyhow::{anyhow, Result};

use crate::models::SearchResult;
use crate::resource_action::{ResourceAction, ResourceKind, ResourceRef};

use super::CommandCtx;

/// Inspect the referenced resource and return pretty-printed JSON output.
///
/// # Errors
/// Fails if the reference is not container-kind or the engine call fails.
pub async fn inspect(ctx: &CommandCtx, reference: &ResourceRef) -> Result<String> {
    if reference.kind != ResourceKind::Container {
        return Err(anyhow!(
            "inspect requires a container reference, got {}",
            reference.kind.as_str()
        ));
    }
    ctx.client
        .get_container_inspect(&reference.engine, &reference.id)
        .await
}

/// Fetch layer history for the referenced image.
///
/// # Errors
/// Fails if the reference is not image-kind or the engine call fails.
pub async fn image_history(ctx: &CommandCtx, reference: &ResourceRef) -> Result<Vec<String>> {
    if reference.kind != ResourceKind::Image {
        return Err(anyhow!(
            "image_history requires an image reference, got {}",
            reference.kind.as_str()
        ));
    }
    ctx.client
        .get_image_history(&reference.engine, &reference.id)
        .await
}

/// Search remote registries for images matching `term`.
///
/// # Errors
/// Fails when the engine search cannot be executed at all.
pub async fn search_images(ctx: &CommandCtx, term: &str) -> Result<Vec<SearchResult>> {
    ctx.client.search_images(&ctx.engines, term).await
}

/// Apply a typed action to the referenced resource.
///
/// Dispatches on [`ResourceRef::kind`] to the matching engine verb.
///
/// # Errors
/// Fails when the engine rejects the mutation or cannot be reached.
pub async fn apply_action(
    ctx: &CommandCtx,
    reference: &ResourceRef,
    action: ResourceAction,
) -> Result<()> {
    match reference.kind {
        ResourceKind::Container => {
            ctx.client
                .action_container(&reference.engine, &reference.id, action)
                .await
        }
        ResourceKind::Image => {
            ctx.client
                .action_image(&reference.engine, &reference.id, action)
                .await
        }
        ResourceKind::Volume => {
            ctx.client
                .action_volume(&reference.engine, &reference.id, action)
                .await
        }
        ResourceKind::Network => {
            ctx.client
                .action_network(&reference.engine, &reference.id, action)
                .await
        }
        ResourceKind::Pod => {
            ctx.client
                .action_pod(&reference.engine, &reference.id, action)
                .await
        }
    }
}
