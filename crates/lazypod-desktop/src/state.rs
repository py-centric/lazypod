// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Desktop application domain state, fuzzy filtering, sorting, and orphan analysis.

use std::collections::{HashMap, HashSet};

use lazypod_core::models::{
    Container, ContainerStats, Image, Network, Pod, PodStats, ResourceStatsSnapshot, Volume,
};

pub use crate::graph_model::{DependencyGraph, DragTarget};
use crate::terminal::TerminalSession;
pub use crate::theme::{format_bytes, fuzzy_match};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavSection {
    #[default]
    Dashboard,
    Containers,
    Pods,
    Images,
    Volumes,
    Networks,
    Graph,
}

impl NavSection {
    #[must_use]
    pub const fn all() -> [Self; 7] {
        [
            Self::Dashboard,
            Self::Containers,
            Self::Pods,
            Self::Images,
            Self::Volumes,
            Self::Networks,
            Self::Graph,
        ]
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Resource Monitor",
            Self::Containers => "Containers",
            Self::Pods => "Pods",
            Self::Images => "Images",
            Self::Volumes => "Volumes",
            Self::Networks => "Networks",
            Self::Graph => "Dependency Graph",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EngineFilter {
    #[default]
    Both,
    Podman,
    Docker,
}

impl EngineFilter {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Both => "Both",
            Self::Podman => "Podman",
            Self::Docker => "Docker",
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Both => Self::Podman,
            Self::Podman => Self::Docker,
            Self::Docker => Self::Both,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortCol {
    Name,
    Status,
    #[default]
    Cpu,
    Memory,
    Network,
    Block,
    Pids,
    Volumes,
}

impl SortCol {
    #[must_use]
    pub const fn default_desc(self) -> bool {
        matches!(
            self,
            Self::Cpu | Self::Memory | Self::Network | Self::Block | Self::Pids
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectedItem {
    Container(String),
    Pod(String),
    Image(String),
    Volume(String),
    Network(String),
}

#[allow(clippy::struct_excessive_bools)]
pub struct DesktopState {
    pub section: NavSection,
    pub sidebar_collapsed: bool,
    pub engine_filter: EngineFilter,
    pub available_engines: Vec<String>,
    pub search_query: String,
    pub filter_orphaned: bool,
    pub sort_col: SortCol,
    pub sort_desc: bool,
    pub collapsed_pods: HashSet<String>,

    pub running: Vec<Container>,
    pub stopped: Vec<Container>,
    pub images: Vec<Image>,
    pub volumes: Vec<Volume>,
    pub networks: Vec<Network>,
    pub pods: Vec<Pod>,
    pub stats_snapshot: ResourceStatsSnapshot,
    pub volume_sizes: HashMap<String, u64>,

    pub selected: Option<SelectedItem>,
    pub logs: Vec<String>,
    pub inspect_json: Option<serde_json::Value>,
    pub inspect_raw: Option<String>,
    pub sidebar_width: f32,
    pub inspector_width: f32,
    pub terminal: Option<TerminalSession>,
    pub terminal_focused: bool,
    pub terminal_height: f32,
    pub active_drag: Option<DragTarget>,
    pub graph: DependencyGraph,
    pub status_message: String,
    pub is_busy: bool,
}

impl Default for DesktopState {
    fn default() -> Self {
        let mut available_engines = Vec::new();
        if std::process::Command::new("podman")
            .arg("--version")
            .output()
            .is_ok()
        {
            available_engines.push("podman".to_owned());
        }
        if std::process::Command::new("docker")
            .arg("--version")
            .output()
            .is_ok()
        {
            available_engines.push("docker".to_owned());
        }
        // Never fabricate engine availability: only binaries present on
        // PATH are reported. An empty list is the honest "no container
        // engine available" state the UI reflects as unavailable.
        Self {
            section: NavSection::Dashboard,
            sidebar_collapsed: false,
            engine_filter: EngineFilter::Both,
            available_engines,
            search_query: String::new(),
            filter_orphaned: false,
            sort_col: SortCol::Cpu,
            sort_desc: true,
            collapsed_pods: HashSet::new(),
            running: Vec::new(),
            stopped: Vec::new(),
            images: Vec::new(),
            volumes: Vec::new(),
            networks: Vec::new(),
            pods: Vec::new(),
            stats_snapshot: ResourceStatsSnapshot::default(),
            volume_sizes: HashMap::new(),
            selected: None,
            logs: Vec::new(),
            inspect_json: None,
            inspect_raw: None,
            sidebar_width: 220.0,
            inspector_width: 380.0,
            terminal: None,
            terminal_focused: false,
            terminal_height: 260.0,
            active_drag: None,
            graph: DependencyGraph::new(),
            status_message: "Ready".to_owned(),
            is_busy: false,
        }
    }
}

impl DesktopState {
    #[must_use]
    pub fn active_engines(&self) -> Vec<String> {
        let desired = match self.engine_filter {
            EngineFilter::Both => vec!["docker".to_owned(), "podman".to_owned()],
            EngineFilter::Podman => vec!["podman".to_owned()],
            EngineFilter::Docker => vec!["docker".to_owned()],
        };
        desired
            .into_iter()
            .filter(|e| self.available_engines.contains(e))
            .collect()
    }

    pub fn set_or_toggle_sort(&mut self, col: SortCol) {
        if self.sort_col == col {
            self.sort_desc = !self.sort_desc;
        } else {
            self.sort_col = col;
            self.sort_desc = col.default_desc();
        }
    }

    #[must_use]
    pub fn volume_users(&self, vol_name: &str) -> Vec<String> {
        self.resource_users(|c| c.get_mounts().iter().any(|m| m == vol_name))
    }

    #[must_use]
    pub fn network_users(&self, net_name: &str) -> Vec<String> {
        self.resource_users(|c| c.get_networks().iter().any(|n| n == net_name))
    }

    fn resource_users<F>(&self, matches: F) -> Vec<String>
    where
        F: Fn(&Container) -> bool,
    {
        let mut users = Vec::new();
        for c in self.running.iter().chain(self.stopped.iter()) {
            if matches(c) {
                let cname = c
                    .get_names()
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| c.id[..std::cmp::min(12, c.id.len())].to_owned());
                let pod_label = c
                    .pod_name
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .or_else(|| {
                        c.pod_id.as_ref().and_then(|pid| {
                            self.pods
                                .iter()
                                .find(|p| &p.id == pid)
                                .map(|p| p.name.clone())
                        })
                    });
                if let Some(pod) = pod_label {
                    users.push(format!("Pod: {pod} / Container: {cname}"));
                } else {
                    users.push(format!("Container: {cname}"));
                }
            }
        }
        users
    }

    #[must_use]
    pub fn is_volume_orphaned(&self, v: &Volume) -> bool {
        self.volume_users(&v.name).is_empty()
    }

    #[must_use]
    pub fn is_network_orphaned(&self, n: &Network) -> bool {
        !matches!(n.name.as_str(), "podman" | "bridge" | "host" | "none")
            && self.network_users(&n.name).is_empty()
    }

    #[must_use]
    pub fn find_container_stats(
        &self,
        engine: &str,
        id: &str,
        name: &str,
    ) -> Option<&ContainerStats> {
        let trimmed = name.trim_start_matches('/');
        self.stats_snapshot
            .pods
            .iter()
            .flat_map(|p| p.containers.iter())
            .chain(self.stats_snapshot.ungrouped_containers.iter())
            .find(|s| {
                s.engine == engine
                    && (s.id == id
                        || id.starts_with(&s.id)
                        || s.id.starts_with(id)
                        || s.name.trim_start_matches('/') == trimmed)
            })
    }

    pub fn sort_pods(&self, pods: &mut [&PodStats]) {
        let desc = self.sort_desc;
        let col = self.sort_col;
        pods.sort_by(|a, b| {
            let ord = match col {
                SortCol::Name => a.pod_name.cmp(&b.pod_name),
                SortCol::Status => a.status.cmp(&b.status),
                SortCol::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
                SortCol::Memory => a.mem_used_bytes.cmp(&b.mem_used_bytes),
                SortCol::Network => {
                    (a.net_rx_bytes + a.net_tx_bytes).cmp(&(b.net_rx_bytes + b.net_tx_bytes))
                }
                SortCol::Block => (a.block_read_bytes + a.block_write_bytes)
                    .cmp(&(b.block_read_bytes + b.block_write_bytes)),
                SortCol::Pids => a.pids.cmp(&b.pids),
                SortCol::Volumes => a.volumes.len().cmp(&b.volumes.len()),
            };
            if desc {
                ord.reverse()
            } else {
                ord
            }
        });
    }

    pub fn sort_containers(&self, containers: &mut [&ContainerStats]) {
        let desc = self.sort_desc;
        let col = self.sort_col;
        containers.sort_by(|a, b| {
            let ord = match col {
                SortCol::Name => a.name.cmp(&b.name),
                SortCol::Status => a.status.cmp(&b.status),
                SortCol::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
                SortCol::Memory => a.mem_used_bytes.cmp(&b.mem_used_bytes),
                SortCol::Network => {
                    (a.net_rx_bytes + a.net_tx_bytes).cmp(&(b.net_rx_bytes + b.net_tx_bytes))
                }
                SortCol::Block => (a.block_read_bytes + a.block_write_bytes)
                    .cmp(&(b.block_read_bytes + b.block_write_bytes)),
                SortCol::Pids => a.pids.cmp(&b.pids),
                SortCol::Volumes => a.volumes.len().cmp(&b.volumes.len()),
            };
            if desc {
                ord.reverse()
            } else {
                ord
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_and_sort_toggle_work() {
        assert!(fuzzy_match("pydb", "pycentric-dev-db-1"));
        assert!(!fuzzy_match("xyz", "pycentric-dev-db-1"));

        let mut st = DesktopState::default();
        assert_eq!(st.sort_col, SortCol::Cpu);
        assert!(st.sort_desc);
        st.set_or_toggle_sort(SortCol::Cpu);
        assert!(!st.sort_desc);
        st.set_or_toggle_sort(SortCol::Name);
        assert_eq!(st.sort_col, SortCol::Name);
        assert!(!st.sort_desc);
    }
}
