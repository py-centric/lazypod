// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Host and per-pod / per-container resource usage models and aggregation.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{Container, Pod};

/// Host-level system resource snapshot collected from `/proc` and root filesystem.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HostMetrics {
    /// Aggregate host CPU usage percentage across all cores.
    pub cpu_percent: f64,
    /// Number of logical CPU cores detected on the host.
    pub cpu_cores: usize,
    /// Per-core CPU usage percentages.
    #[serde(default)]
    pub per_core_cpu: Vec<f64>,
    /// 1-minute system load average.
    pub load_avg_1m: f64,
    /// 5-minute system load average.
    pub load_avg_5m: f64,
    /// 15-minute system load average.
    pub load_avg_15m: f64,
    /// Total physical RAM in bytes.
    pub mem_total_bytes: u64,
    /// Used physical RAM in bytes.
    pub mem_used_bytes: u64,
    /// Available physical RAM in bytes.
    pub mem_available_bytes: u64,
    /// Total swap space in bytes.
    pub swap_total_bytes: u64,
    /// Used swap space in bytes.
    pub swap_used_bytes: u64,
    /// Cumulative host network bytes received.
    pub net_rx_bytes: u64,
    /// Cumulative host network bytes transmitted.
    pub net_tx_bytes: u64,
    /// Total root filesystem capacity in bytes.
    pub disk_total_bytes: u64,
    /// Used root filesystem space in bytes.
    pub disk_used_bytes: u64,
}

impl HostMetrics {
    /// Host memory utilization as a percentage in `[0.0, 100.0]`.
    #[must_use]
    pub fn mem_percent(&self) -> f64 {
        if self.mem_total_bytes == 0 {
            0.0
        } else {
            (self.mem_used_bytes as f64 / self.mem_total_bytes as f64) * 100.0
        }
    }

    /// Host disk utilization as a percentage in `[0.0, 100.0]`.
    #[must_use]
    pub fn disk_percent(&self) -> f64 {
        if self.disk_total_bytes == 0 {
            0.0
        } else {
            (self.disk_used_bytes as f64 / self.disk_total_bytes as f64) * 100.0
        }
    }
}

/// Live resource usage metrics for a single container.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ContainerStats {
    /// Owning engine identifier (`"podman"` or `"docker"`).
    pub engine: String,
    /// Container ID.
    pub id: String,
    /// Container name.
    pub name: String,
    /// Container status summary.
    pub status: String,
    /// Owning pod ID if running inside a pod.
    pub pod_id: Option<String>,
    /// Owning pod name if running inside a pod.
    pub pod_name: Option<String>,
    /// Container CPU utilization percentage.
    pub cpu_percent: f64,
    /// Current resident/working memory usage in bytes.
    pub mem_used_bytes: u64,
    /// Configured memory cgroup limit in bytes.
    pub mem_limit_bytes: u64,
    /// Memory utilization percentage relative to `mem_limit_bytes`.
    pub mem_percent: f64,
    /// Cumulative network ingress in bytes.
    pub net_rx_bytes: u64,
    /// Cumulative network egress in bytes.
    pub net_tx_bytes: u64,
    /// Cumulative block device read bytes.
    pub block_read_bytes: u64,
    /// Cumulative block device write bytes.
    pub block_write_bytes: u64,
    /// Active process/thread count inside the container.
    pub pids: u64,
    /// Attached volume names or mount identifiers.
    pub volumes: Vec<String>,
}

/// Aggregated resource usage metrics for a pod and its member containers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PodStats {
    /// Pod ID.
    pub pod_id: String,
    /// Pod name.
    pub pod_name: String,
    /// Owning engine identifier.
    pub engine: String,
    /// Pod status summary.
    pub status: String,
    /// Summed CPU utilization percentage across member containers.
    pub cpu_percent: f64,
    /// Summed memory usage in bytes across member containers.
    pub mem_used_bytes: u64,
    /// Combined memory limit in bytes across member containers.
    pub mem_limit_bytes: u64,
    /// Summed network ingress in bytes.
    pub net_rx_bytes: u64,
    /// Summed network egress in bytes.
    pub net_tx_bytes: u64,
    /// Summed block read bytes.
    pub block_read_bytes: u64,
    /// Summed block write bytes.
    pub block_write_bytes: u64,
    /// Total active PIDs across member containers.
    pub pids: u64,
    /// Deduplicated volume identifiers attached to pod containers.
    pub volumes: Vec<String>,
    /// Individual container stats belonging to this pod.
    pub containers: Vec<ContainerStats>,
}

/// Unified host + per-pod + ungrouped container resource snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResourceStatsSnapshot {
    /// Host-level CPU, memory, load, network, and disk metrics.
    pub host: HostMetrics,
    /// Aggregated stats for each discovered pod.
    pub pods: Vec<PodStats>,
    /// Stats for containers not belonging to any pod.
    pub ungrouped_containers: Vec<ContainerStats>,
    /// UTC timestamp when the snapshot was collected.
    pub collected_at: DateTime<Utc>,
}

impl Default for ResourceStatsSnapshot {
    fn default() -> Self {
        Self {
            host: HostMetrics::default(),
            pods: Vec::new(),
            ungrouped_containers: Vec::new(),
            collected_at: Utc::now(),
        }
    }
}

/// Aggregate raw container stats with known pods and container metadata into a
/// hierarchical `ResourceStatsSnapshot`.
#[must_use]
pub fn build_resource_stats_snapshot(
    host: HostMetrics,
    pods: &[Pod],
    containers: &[Container],
    raw_stats: Vec<ContainerStats>,
) -> ResourceStatsSnapshot {
    let mut stats_by_key: HashMap<(String, String), ContainerStats> = HashMap::new();
    for stat in raw_stats {
        stats_by_key.insert((stat.engine.clone(), stat.id.clone()), stat);
    }

    let mut pod_index: HashMap<(String, String), usize> = HashMap::new();
    let mut pod_stats: Vec<PodStats> = Vec::with_capacity(pods.len());
    for pod in pods {
        pod_index.insert((pod.engine.clone(), pod.id.clone()), pod_stats.len());
        pod_stats.push(PodStats {
            pod_id: pod.id.clone(),
            pod_name: pod.name.clone(),
            engine: pod.engine.clone(),
            status: pod.status.clone(),
            ..PodStats::default()
        });
    }

    let mut ungrouped_containers = Vec::new();
    for container in containers {
        let cname = container
            .get_names()
            .into_iter()
            .next()
            .unwrap_or_else(|| container.id.clone());
        let mut entry = stats_by_key
            .remove(&(container.engine.clone(), container.id.clone()))
            .or_else(|| find_by_short_id(&mut stats_by_key, &container.engine, &container.id))
            .or_else(|| find_by_name(&mut stats_by_key, &container.engine, &cname))
            .unwrap_or_else(|| ContainerStats {
                engine: container.engine.clone(),
                id: container.id.clone(),
                name: cname,
                ..ContainerStats::default()
            });

        entry.status = container.get_state_str();
        entry.pod_id.clone_from(&container.pod_id);

        if let Some(pod_id) = &container.pod_id {
            if let Some(&idx) = pod_index.get(&(container.engine.clone(), pod_id.clone())) {
                let pod = &mut pod_stats[idx];
                entry.pod_name = Some(pod.pod_name.clone());
                pod.cpu_percent += entry.cpu_percent;
                pod.mem_used_bytes = pod.mem_used_bytes.saturating_add(entry.mem_used_bytes);
                pod.mem_limit_bytes = pod.mem_limit_bytes.saturating_add(entry.mem_limit_bytes);
                pod.net_rx_bytes = pod.net_rx_bytes.saturating_add(entry.net_rx_bytes);
                pod.net_tx_bytes = pod.net_tx_bytes.saturating_add(entry.net_tx_bytes);
                pod.block_read_bytes = pod.block_read_bytes.saturating_add(entry.block_read_bytes);
                pod.block_write_bytes = pod
                    .block_write_bytes
                    .saturating_add(entry.block_write_bytes);
                pod.pids = pod.pids.saturating_add(entry.pids);
                pod.containers.push(entry);
                continue;
            }
        }
        ungrouped_containers.push(entry);
    }

    for pod in &mut pod_stats {
        let mut vols = BTreeSet::new();
        for c in &pod.containers {
            for v in &c.volumes {
                vols.insert(v.clone());
            }
        }
        pod.volumes = vols.into_iter().collect();
    }

    ResourceStatsSnapshot {
        host,
        pods: pod_stats,
        ungrouped_containers,
        collected_at: Utc::now(),
    }
}

fn find_by_short_id(
    map: &mut HashMap<(String, String), ContainerStats>,
    engine: &str,
    full_id: &str,
) -> Option<ContainerStats> {
    let matched_key = map
        .keys()
        .find(|(eng, id)| {
            eng == engine && (full_id.starts_with(id.as_str()) || id.starts_with(full_id))
        })
        .cloned();
    matched_key.and_then(|k| map.remove(&k))
}

fn find_by_name(
    map: &mut HashMap<(String, String), ContainerStats>,
    engine: &str,
    name: &str,
) -> Option<ContainerStats> {
    let trimmed = name.trim_start_matches('/');
    let matched_key = map
        .iter()
        .find(|((eng, _), stat)| eng == engine && stat.name.trim_start_matches('/') == trimmed)
        .map(|(k, _)| k.clone());
    matched_key.and_then(|k| map.remove(&k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregates_pod_and_ungrouped_stats() {
        let pod = Pod {
            engine: "podman".into(),
            id: "pod-1".into(),
            name: "web-pod".into(),
            status: "Running".into(),
            created: None,
            labels: None,
            num_containers: Some(1),
            containers: vec![],
        };
        let mut c1: Container = serde_json::from_str(
            r#"{"id":"c1-full-id","name":"api","image":"alpine","state":"running","pod_id":"pod-1"}"#,
        )
        .expect("deserialize c1");
        c1.engine = "podman".into();
        let mut c2: Container = serde_json::from_str(
            r#"{"id":"c2-full-id","name":"solo","image":"redis","state":"running"}"#,
        )
        .expect("deserialize c2");
        c2.engine = "podman".into();
        let raw = vec![
            ContainerStats {
                engine: "podman".into(),
                id: "c1-full".into(),
                name: "api".into(),
                cpu_percent: 12.5,
                mem_used_bytes: 1024,
                mem_limit_bytes: 4096,
                net_rx_bytes: 100,
                net_tx_bytes: 200,
                pids: 4,
                volumes: vec!["vol-data".into()],
                ..ContainerStats::default()
            },
            ContainerStats {
                engine: "podman".into(),
                id: "c2-full-id".into(),
                name: "solo".into(),
                cpu_percent: 3.0,
                mem_used_bytes: 512,
                pids: 2,
                volumes: vec!["vol-cache".into()],
                ..ContainerStats::default()
            },
        ];

        let snap = build_resource_stats_snapshot(HostMetrics::default(), &[pod], &[c1, c2], raw);
        assert_eq!(snap.pods.len(), 1);
        assert!((snap.pods[0].cpu_percent - 12.5).abs() < f64::EPSILON);
        assert_eq!(snap.pods[0].mem_used_bytes, 1024);
        assert_eq!(snap.pods[0].volumes, vec!["vol-data"]);
        assert_eq!(snap.pods[0].containers.len(), 1);
        assert_eq!(snap.ungrouped_containers.len(), 1);
        assert_eq!(snap.ungrouped_containers[0].name, "solo");
        assert_eq!(snap.ungrouped_containers[0].volumes, vec!["vol-cache"]);
    }
}
