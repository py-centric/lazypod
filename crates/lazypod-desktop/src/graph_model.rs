// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Dependency graph data model, filters, and clustered layout for Pods, Containers, Images, Volumes, and Networks.

use std::collections::{HashMap, HashSet};

use lazypod_core::models::{Container, Image, Network, Pod, Volume};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Pod,
    Container,
    Image,
    Volume,
    Network,
}

impl NodeKind {
    #[must_use]
    pub const fn badge(self) -> &'static str {
        match self {
            Self::Pod => "POD",
            Self::Container => "CTR",
            Self::Image => "IMG",
            Self::Volume => "VOL",
            Self::Network => "NET",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GraphNode {
    pub id: String,
    pub raw_id: String,
    pub engine: String,
    pub kind: NodeKind,
    pub label: String,
    pub subtitle: String,
    pub is_running: bool,
    pub is_infra: bool,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone)]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    pub kind: NodeKind,
}

#[derive(Debug, Clone)]
pub enum DragTarget {
    SidebarResize {
        start_x: f32,
        start_w: f32,
    },
    InspectorResize {
        start_x: f32,
        start_w: f32,
    },
    TerminalResize {
        start_y: f32,
        start_h: f32,
    },
    GraphNode {
        id: String,
        start_mouse: (f32, f32),
        start_pos: (f32, f32),
    },
    GraphPan {
        start_mouse: (f32, f32),
        start_pan: (f32, f32),
    },
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone)]
pub struct GraphFilters {
    pub running_only: bool,
    pub hide_infra: bool,
    pub connected_only: bool,
    pub show_pods: bool,
    pub show_containers: bool,
    pub show_images: bool,
    pub show_volumes: bool,
    pub show_networks: bool,
}

impl Default for GraphFilters {
    fn default() -> Self {
        Self {
            running_only: true,
            hide_infra: true,
            connected_only: false,
            show_pods: true,
            show_containers: true,
            show_images: false,
            show_volumes: true,
            show_networks: true,
        }
    }
}

#[derive(Debug, Default)]
pub struct DependencyGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub filters: GraphFilters,
    pub pan: (f32, f32),
    pub zoom: f32,
}

impl DependencyGraph {
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            filters: GraphFilters::default(),
            pan: (32.0, 24.0),
            zoom: 1.0,
        }
    }

    /// Rebuild nodes and edges with pod-clustered layout, preserving user-dragged coordinates.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cast_precision_loss
    )]
    pub fn rebuild(
        &mut self,
        pods: &[Pod],
        running: &[Container],
        stopped: &[Container],
        images: &[Image],
        volumes: &[Volume],
        networks: &[Network],
        preserve_positions: bool,
    ) {
        let old_pos: HashMap<String, (f32, f32)> = if preserve_positions {
            self.nodes
                .iter()
                .map(|n| (n.id.clone(), (n.x, n.y)))
                .collect()
        } else {
            HashMap::new()
        };
        let place = |id: &str, def_x: f32, def_y: f32| -> (f32, f32) {
            old_pos.get(id).copied().unwrap_or((def_x, def_y))
        };

        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let all_ctrs: Vec<&Container> = running.iter().chain(stopped.iter()).collect();
        let mut placed_ctrs: HashSet<String> = HashSet::new();
        let mut row_y = 20.0_f32;

        // Clustered Pod -> Member Containers layout so Pod edges are horizontal and clean.
        for p in pods {
            let pod_nid = format!("pod:{}", p.id);
            let pod_running = p.status.eq_ignore_ascii_case("running");
            let members: Vec<&Container> = all_ctrs
                .iter()
                .copied()
                .filter(|c| {
                    c.pod_id.as_deref() == Some(p.id.as_str())
                        || c.pod_name.as_deref() == Some(p.name.as_str())
                })
                .collect();

            let cluster_start_y = row_y;
            let (px, py) = place(&pod_nid, 20.0, cluster_start_y);
            nodes.push(GraphNode {
                id: pod_nid.clone(),
                raw_id: p.id.clone(),
                engine: p.engine.clone(),
                kind: NodeKind::Pod,
                label: p.name.clone(),
                subtitle: format!("{} · {}", p.engine, p.status),
                is_running: pod_running,
                is_infra: false,
                x: px,
                y: py,
            });

            if members.is_empty() {
                row_y += 84.0;
            } else {
                for c in members {
                    let cname = c
                        .get_names()
                        .into_iter()
                        .next()
                        .unwrap_or_else(|| c.id[..std::cmp::min(12, c.id.len())].to_owned());
                    let c_nid = format!("ctr:{}", c.id);
                    placed_ctrs.insert(c.id.clone());
                    let (cx, cy) = place(&c_nid, 340.0, row_y);
                    row_y += 84.0;
                    nodes.push(GraphNode {
                        id: c_nid.clone(),
                        raw_id: c.id.clone(),
                        engine: c.engine.clone(),
                        kind: NodeKind::Container,
                        is_infra: cname.ends_with("-infra"),
                        label: cname,
                        subtitle: format!("{} · {}", c.engine, c.get_state_str()),
                        is_running: c.is_running(),
                        x: cx,
                        y: cy,
                    });
                    edges.push(GraphEdge {
                        from: pod_nid.clone(),
                        to: c_nid,
                        kind: NodeKind::Pod,
                    });
                }
            }
        }

        // Standalone containers (not inside any pod)
        for c in &all_ctrs {
            if placed_ctrs.contains(&c.id) {
                continue;
            }
            let cname = c
                .get_names()
                .into_iter()
                .next()
                .unwrap_or_else(|| c.id[..std::cmp::min(12, c.id.len())].to_owned());
            let c_nid = format!("ctr:{}", c.id);
            let (cx, cy) = place(&c_nid, 340.0, row_y);
            row_y += 84.0;
            nodes.push(GraphNode {
                id: c_nid,
                raw_id: c.id.clone(),
                engine: c.engine.clone(),
                kind: NodeKind::Container,
                is_infra: cname.ends_with("-infra"),
                label: cname,
                subtitle: format!("{} · {}", c.engine, c.get_state_str()),
                is_running: c.is_running(),
                x: cx,
                y: cy,
            });
        }

        // Column 2: Networks & Volumes
        let mut col2_y = 20.0_f32;
        for n in networks {
            let nid = format!("net:{}", n.id);
            let (x, y) = place(&nid, 680.0, col2_y);
            col2_y += 84.0;
            let mut active = false;
            for c in &all_ctrs {
                if c.get_networks().iter().any(|net| net == &n.name) {
                    if c.is_running() {
                        active = true;
                    }
                    edges.push(GraphEdge {
                        from: format!("ctr:{}", c.id),
                        to: nid.clone(),
                        kind: NodeKind::Network,
                    });
                }
            }
            nodes.push(GraphNode {
                id: nid,
                raw_id: n.id.clone(),
                engine: n.engine.clone(),
                kind: NodeKind::Network,
                label: n.name.clone(),
                subtitle: format!("{} · {}", n.engine, n.driver),
                is_running: active,
                is_infra: false,
                x,
                y,
            });
        }

        for v in volumes {
            let nid = format!("vol:{}", v.name);
            let (x, y) = place(&nid, 680.0, col2_y);
            col2_y += 84.0;
            let mut active = false;
            for c in &all_ctrs {
                if c.get_mounts().iter().any(|m| m.contains(&v.name)) {
                    if c.is_running() {
                        active = true;
                    }
                    edges.push(GraphEdge {
                        from: format!("ctr:{}", c.id),
                        to: nid.clone(),
                        kind: NodeKind::Volume,
                    });
                }
            }
            nodes.push(GraphNode {
                id: nid,
                raw_id: v.name.clone(),
                engine: v.engine.clone(),
                kind: NodeKind::Volume,
                label: v.name.clone(),
                subtitle: format!("{} · {}", v.engine, v.driver),
                is_running: active,
                is_infra: false,
                x,
                y,
            });
        }

        // Column 3: Images
        let mut col3_y = 20.0_f32;
        for img in images {
            let iname = img
                .get_names()
                .into_iter()
                .next()
                .unwrap_or_else(|| img.id[..std::cmp::min(12, img.id.len())].to_owned());
            let nid = format!("img:{}", img.id);
            let (x, y) = place(&nid, 1000.0, col3_y);
            col3_y += 84.0;
            let mut active = false;
            for c in &all_ctrs {
                if c.image == iname || c.image == img.id {
                    if c.is_running() {
                        active = true;
                    }
                    edges.push(GraphEdge {
                        from: format!("ctr:{}", c.id),
                        to: nid.clone(),
                        kind: NodeKind::Image,
                    });
                }
            }
            nodes.push(GraphNode {
                id: nid,
                raw_id: img.id.clone(),
                engine: img.engine.clone(),
                kind: NodeKind::Image,
                label: iname,
                subtitle: img.get_size_str(),
                is_running: active,
                is_infra: false,
                x,
                y,
            });
        }

        self.nodes = nodes;
        self.edges = edges;
    }
}
