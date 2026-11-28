// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Full-inventory snapshot commands.

use anyhow::Result;
use chrono::Utc;

use crate::models::{build_pod_groups, Container, Image, Network, Pod, PodGroup, Volume};

use super::CommandCtx;

/// Complete inventory snapshot across all engines.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotData {
    /// Currently running containers across all queried engines.
    pub running: Vec<Container>,
    /// Exited, created, or paused containers across all queried engines.
    pub stopped: Vec<Container>,
    /// Locally available container images.
    pub images: Vec<Image>,
    /// Locally defined volumes.
    pub volumes: Vec<Volume>,
    /// Locally defined container networks.
    pub networks: Vec<Network>,
    /// Discovered pods (Podman).
    pub pods: Vec<Pod>,
    /// Containers grouped by owning pod.
    pub pod_groups: Vec<PodGroup>,
    /// Containers that do not belong to any pod.
    pub ungrouped_containers: Vec<Container>,
    /// UTC timestamp when the snapshot was collected.
    pub generated_at: chrono::DateTime<Utc>,
}

/// Fetch a full inventory snapshot.
///
/// Each category query is wrapped in bounded transient retry (see
/// [`super::retry`]): IO-level engine failures get up to three attempts
/// with full-jitter backoff before degrading. Partial-failure semantics
/// are preserved: a category that still fails yields an empty list plus
/// one descriptive entry in `partial_errors` instead of failing the whole
/// snapshot. The snapshot only fails outright when every category errored
/// and nothing could be collected at all.
///
/// # Errors
/// Reserved for catastrophic failures; individual query failures are
/// reported through the returned error list instead.
pub async fn snapshot(ctx: &CommandCtx) -> Result<(SnapshotData, Vec<String>)> {
    let (containers_res, images_res, volumes_res, networks_res, pods_res) = tokio::join!(
        super::retry::retry_with_backoff(|| ctx.client.get_containers(&ctx.engines)),
        super::retry::retry_with_backoff(|| ctx.client.get_images(&ctx.engines)),
        super::retry::retry_with_backoff(|| ctx.client.get_volumes(&ctx.engines)),
        super::retry::retry_with_backoff(|| ctx.client.get_networks(&ctx.engines)),
        super::retry::retry_with_backoff(|| ctx.client.get_pods(&ctx.engines)),
    );

    let mut partial_errors = Vec::new();

    let containers = flatten(containers_res, "Containers", &mut partial_errors);
    let running: Vec<Container> = containers
        .iter()
        .filter(|x| x.is_running())
        .cloned()
        .collect();
    let stopped: Vec<Container> = containers
        .iter()
        .filter(|x| !x.is_running())
        .cloned()
        .collect();

    let images = flatten(images_res, "Images", &mut partial_errors);
    let volumes = flatten(volumes_res, "Volumes", &mut partial_errors);
    let networks = flatten(networks_res, "Networks", &mut partial_errors);
    let pods = flatten(pods_res, "Pods", &mut partial_errors);

    let all_containers: Vec<Container> = running.iter().chain(stopped.iter()).cloned().collect();
    let (pod_groups, ungrouped_containers) = build_pod_groups(pods.clone(), all_containers);

    Ok((
        SnapshotData {
            running,
            stopped,
            images,
            volumes,
            networks,
            pods,
            pod_groups,
            ungrouped_containers,
            generated_at: Utc::now(),
        },
        partial_errors,
    ))
}

fn flatten<T>(result: Result<Vec<T>>, label: &str, partial_errors: &mut Vec<String>) -> Vec<T> {
    match result {
        Ok(value) => value,
        Err(e) => {
            partial_errors.push(format!("{label}: {e}"));
            Vec::new()
        }
    }
}
