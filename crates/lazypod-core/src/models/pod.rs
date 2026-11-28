use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, UNIX_EPOCH};

/// Podman pod descriptor returned by `podman pod ps --format json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pod {
    /// Engine-assigned pod identifier.
    #[serde(rename = "id", alias = "Id", alias = "ID", default)]
    pub id: String,
    /// Human-readable pod name.
    #[serde(rename = "name", alias = "Name", default)]
    pub name: String,
    /// Current pod lifecycle status (for example `Running` or `Exited`).
    #[serde(rename = "status", alias = "Status", default)]
    pub status: String,
    /// Pod creation timestamp as raw epoch seconds or formatted string.
    #[serde(rename = "createdat", alias = "CreatedAt", alias = "Created", default)]
    pub created: Option<serde_json::Value>,
    /// Optional pod labels map.
    #[serde(rename = "labels", alias = "Labels", default)]
    pub labels: Option<HashMap<String, String>>,
    /// Number of containers in the pod (from `podman pod ps --format json`).
    #[serde(rename = "numberofcontainers", alias = "NumberOfContainers", default)]
    pub num_containers: Option<u32>,
    /// Containers in the pod (from `podman pod ps --format json`).
    /// This is populated directly from the pod ps output, not from a separate query.
    #[serde(rename = "containers", alias = "Containers", default)]
    pub containers: Vec<PodContainer>,
    /// Owning engine identifier (typically `"podman"`).
    #[serde(default)]
    pub engine: String,
}

/// A container within a pod, as reported by `podman pod ps --format json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PodContainer {
    /// Container identifier.
    #[serde(rename = "id", alias = "Id", alias = "ID", default)]
    pub id: String,
    /// Container name(s) reported inside the pod summary.
    #[serde(rename = "names", alias = "Names", alias = "Name", default)]
    pub names: Option<serde_json::Value>,
    /// Container status string inside the pod.
    #[serde(rename = "status", alias = "Status", default)]
    pub status: Option<String>,
}

impl PodContainer {
    /// Returns the primary container name, falling back to a 12-char short ID.
    #[must_use]
    pub fn get_name(&self) -> String {
        if let Some(v) = &self.names {
            if let Some(arr) = v.as_array() {
                if let Some(first) = arr.first() {
                    if let Some(s) = first.as_str() {
                        return s.to_string();
                    }
                }
            } else if let Some(s) = v.as_str() {
                return s.to_string();
            }
        }
        self.id[..std::cmp::min(12, self.id.len())].to_string()
    }

    /// Returns the container status string, defaulting to `"unknown"`.
    #[must_use]
    pub fn get_status_str(&self) -> String {
        self.status.clone().unwrap_or_else(|| "unknown".to_string())
    }
}

impl Pod {
    /// Formats the pod creation timestamp as `YYYY-MM-DD HH:MM:SS` or raw string.
    #[allow(clippy::cast_sign_loss)]
    #[must_use]
    pub fn get_created_str(&self) -> String {
        if let Some(v) = &self.created {
            if let Some(n) = v.as_i64() {
                if n >= 0 {
                    let d = UNIX_EPOCH + Duration::from_secs(n as u64);
                    let datetime: DateTime<Utc> = d.into();
                    return datetime.format("%Y-%m-%d %H:%M:%S").to_string();
                }
                return format!("{n} (raw)");
            } else if let Some(s) = v.as_str() {
                return s.to_string();
            }
        }
        "Unknown".to_string()
    }

    /// Returns pod labels as a vector of `(key, value)` pairs.
    #[allow(dead_code)]
    #[must_use]
    pub fn get_labels_vec(&self) -> Vec<(String, String)> {
        self.labels
            .as_ref()
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default()
    }

    /// True when Podman reports the pod as running.
    #[allow(dead_code)]
    #[must_use]
    pub fn is_running(&self) -> bool {
        let s = self.status.to_lowercase();
        s.contains("running") || s.contains("up")
    }

    /// Get all container names from the pod's Containers array.
    #[allow(dead_code)]
    #[must_use]
    pub fn get_container_names(&self) -> Vec<String> {
        self.containers.iter().map(PodContainer::get_name).collect()
    }
}
