// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Dependency graph data model and layered auto-layout for Pods, Containers, Images, Volumes, and Networks.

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

#[derive(Debug, Default)]
pub struct DependencyGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub pan: (f32, f32),
    pub zoom: f32,
}

impl DependencyGraph {
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            pan: (24.0, 24.0),
            zoom: 1.0,
        }
    }

    /// Rebuild nodes and edges from current engine inventory, preserving user-dragged coordinates.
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

        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let mut seen_nodes = HashSet::new();

        let place = |id: &str, def_x: f32, def_y: f32| -> (f32, f32) {
            old_pos.get(id).copied().unwrap_or((def_x, def_y))
        };

        // Column 0: Pods
        for (i, p) in pods.iter().enumerate() {
            let nid = format!("pod:{}", p.id);
            let (x, y) = place(&nid, 20.0, 20.0 + (i as f32) * 92.0);
            seen_nodes.insert(nid.clone());
            nodes.push(GraphNode {
                id: nid,
                raw_id: p.id.clone(),
                engine: p.engine.clone(),
                kind: NodeKind::Pod,
                label: p.name.clone(),
                subtitle: format!("{} · {}", p.engine, p.status),
                x,
                y,
            });
        }

        // Column 1: Containers
        let all_ctrs: Vec<&Container> = running.iter().chain(stopped.iter()).collect();
        for (i, c) in all_ctrs.iter().enumerate() {
            let cname = c
                .get_names()
                .into_iter()
                .next()
                .unwrap_or_else(|| c.id[..std::cmp::min(12, c.id.len())].to_owned());
            let nid = format!("ctr:{}", c.id);
            let (x, y) = place(&nid, 290.0, 20.0 + (i as f32) * 86.0);
            seen_nodes.insert(nid.clone());
            nodes.push(GraphNode {
                id: nid.clone(),
                raw_id: c.id.clone(),
                engine: c.engine.clone(),
                kind: NodeKind::Container,
                label: cname,
                subtitle: format!("{} · {}", c.engine, c.get_state_str()),
                x,
                y,
            });

            if let Some(pid) = &c.pod_id {
                let pod_nid = format!("pod:{pid}");
                if seen_nodes.contains(&pod_nid) {
                    edges.push(GraphEdge {
                        from: pod_nid,
                        to: nid.clone(),
                        kind: NodeKind::Pod,
                    });
                }
            } else if let Some(pname) = &c.pod_name {
                if let Some(p) = pods.iter().find(|p| &p.name == pname) {
                    edges.push(GraphEdge {
                        from: format!("pod:{}", p.id),
                        to: nid.clone(),
                        kind: NodeKind::Pod,
                    });
                }
            }
        }

        // Column 2: Images, Volumes, Networks (only connected or all if small)
        let mut col2_y = 20.0_f32;
        for img in images {
            let iname = img
                .get_names()
                .into_iter()
                .next()
                .unwrap_or_else(|| img.id[..std::cmp::min(12, img.id.len())].to_owned());
            let used_by: Vec<String> = all_ctrs
                .iter()
                .filter(|c| c.image == iname || c.image == img.id)
                .map(|c| format!("ctr:{}", c.id))
                .collect();
            if used_by.is_empty() && images.len() > 12 {
                continue;
            }
            let nid = format!("img:{}", img.id);
            let (x, y) = place(&nid, 580.0, col2_y);
            col2_y += 78.0;
            nodes.push(GraphNode {
                id: nid.clone(),
                raw_id: img.id.clone(),
                engine: img.engine.clone(),
                kind: NodeKind::Image,
                label: iname,
                subtitle: img.get_size_str(),
                x,
                y,
            });
            for c_nid in used_by {
                edges.push(GraphEdge {
                    from: c_nid,
                    to: nid.clone(),
                    kind: NodeKind::Image,
                });
            }
        }

        for v in volumes {
            let nid = format!("vol:{}", v.name);
            let (x, y) = place(&nid, 580.0, col2_y);
            col2_y += 78.0;
            nodes.push(GraphNode {
                id: nid.clone(),
                raw_id: v.name.clone(),
                engine: v.engine.clone(),
                kind: NodeKind::Volume,
                label: v.name.clone(),
                subtitle: v.driver.clone(),
                x,
                y,
            });
            for c in &all_ctrs {
                if c.get_mounts().iter().any(|m| m.contains(&v.name)) {
                    edges.push(GraphEdge {
                        from: format!("ctr:{}", c.id),
                        to: nid.clone(),
                        kind: NodeKind::Volume,
                    });
                }
            }
        }

        for n in networks {
            let nid = format!("net:{}", n.id);
            let (x, y) = place(&nid, 580.0, col2_y);
            col2_y += 78.0;
            nodes.push(GraphNode {
                id: nid.clone(),
                raw_id: n.id.clone(),
                engine: n.engine.clone(),
                kind: NodeKind::Network,
                label: n.name.clone(),
                subtitle: n.driver.clone(),
                x,
                y,
            });
            for c in &all_ctrs {
                if c.get_networks().iter().any(|net| net == &n.name) {
                    edges.push(GraphEdge {
                        from: format!("ctr:{}", c.id),
                        to: nid.clone(),
                        kind: NodeKind::Network,
                    });
                }
            }
        }

        self.nodes = nodes;
        self.edges = edges;
    }
}
