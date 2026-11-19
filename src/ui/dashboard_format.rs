// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

use crate::app::DashboardSort;

pub(super) fn sort_pods(
    pods: &mut [&lazypod_core::models::PodStats],
    sort: DashboardSort,
    desc: bool,
) {
    pods.sort_by(|a, b| {
        let ord = match sort {
            DashboardSort::Name => a.pod_name.cmp(&b.pod_name),
            DashboardSort::Status => a.status.cmp(&b.status),
            DashboardSort::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
            DashboardSort::Memory => a.mem_used_bytes.cmp(&b.mem_used_bytes),
            DashboardSort::Network => {
                (a.net_rx_bytes + a.net_tx_bytes).cmp(&(b.net_rx_bytes + b.net_tx_bytes))
            }
            DashboardSort::Block => (a.block_read_bytes + a.block_write_bytes)
                .cmp(&(b.block_read_bytes + b.block_write_bytes)),
            DashboardSort::Pids => a.pids.cmp(&b.pids),
            DashboardSort::Volumes => a.volumes.len().cmp(&b.volumes.len()),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
}

pub(super) fn sort_containers(
    containers: &mut [&lazypod_core::models::ContainerStats],
    sort: DashboardSort,
    desc: bool,
) {
    containers.sort_by(|a, b| {
        let ord = match sort {
            DashboardSort::Name => a.name.cmp(&b.name),
            DashboardSort::Status => a.status.cmp(&b.status),
            DashboardSort::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
            DashboardSort::Memory => a.mem_used_bytes.cmp(&b.mem_used_bytes),
            DashboardSort::Network => {
                (a.net_rx_bytes + a.net_tx_bytes).cmp(&(b.net_rx_bytes + b.net_tx_bytes))
            }
            DashboardSort::Block => (a.block_read_bytes + a.block_write_bytes)
                .cmp(&(b.block_read_bytes + b.block_write_bytes)),
            DashboardSort::Pids => a.pids.cmp(&b.pids),
            DashboardSort::Volumes => a.volumes.len().cmp(&b.volumes.len()),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
}

pub(super) fn format_mem_cell(used: u64, limit: u64) -> String {
    if limit > 0 {
        format!("{} / {}", format_bytes(used), format_bytes(limit))
    } else {
        format_bytes(used)
    }
}

pub(super) fn format_volumes(volumes: &[String]) -> String {
    if volumes.is_empty() {
        "-".to_owned()
    } else {
        volumes.join(", ")
    }
}

/// Format a byte count into a compact human-readable string (`B`, `KiB`, `MiB`, `GiB`).
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.1}GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1}MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1}KiB", b / KIB)
    } else {
        format!("{bytes}B")
    }
}

/// Compute a centered `Rect` occupying `(percent_x%, percent_y%)` of `r`.
#[must_use]
pub fn centered_rect(
    percent_x: u16,
    percent_y: u16,
    r: ratatui::layout::Rect,
) -> ratatui::layout::Rect {
    use ratatui::layout::{Constraint, Direction, Layout};
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
