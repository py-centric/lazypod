// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Unified btop/btm-style resource dashboard rendering host and per-pod / per-container metrics.

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Gauge, Paragraph, Row, Sparkline, Table, TableState},
    Frame,
};

use crate::app::{App, DashboardSort};
use crate::ui::dashboard_format::{
    format_bytes, format_mem_cell, format_volumes, sort_containers, sort_pods,
};
use crate::ui::theme::Theme;

/// Render the full-screen unified resource monitor (host + per-pod -> per-container).
pub fn draw_dashboard(f: &mut Frame, app: &App, area: Rect) {
    let theme = Theme::current();

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(8), Constraint::Min(8)])
        .split(area);

    draw_host_overview(f, app, rows[0], theme);
    draw_pod_container_table(f, app, rows[1], theme);
}

fn draw_host_overview(f: &mut Frame, app: &App, area: Rect, theme: Theme) {
    let host = &app.stats_snapshot.host;
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(36),
            Constraint::Percentage(32),
            Constraint::Percentage(32),
        ])
        .split(area);

    let cpu_color = theme.usage_color(host.cpu_percent);
    let cpu_block = theme.block(
        format!(
            " Host CPU ({} cores) | Load {:.2} {:.2} {:.2} ",
            host.cpu_cores, host.load_avg_1m, host.load_avg_5m, host.load_avg_15m
        ),
        true,
    );
    let cpu_inner = cpu_block.inner(cols[0]);
    f.render_widget(cpu_block, cols[0]);

    let cpu_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Min(1),
        ])
        .split(cpu_inner);

    let cpu_gauge = Gauge::default()
        .ratio((host.cpu_percent / 100.0).clamp(0.0, 1.0))
        .label(format!("{:>5.1}%", host.cpu_percent))
        .gauge_style(Style::default().fg(cpu_color));
    f.render_widget(cpu_gauge, cpu_chunks[0]);

    let spark_data: &[u64] = if app.host_cpu_history.is_empty() {
        &[0]
    } else {
        &app.host_cpu_history
    };
    let sparkline = Sparkline::default()
        .data(spark_data)
        .max(100)
        .style(Style::default().fg(cpu_color));
    f.render_widget(sparkline, cpu_chunks[1]);

    let cores_line = if host.per_core_cpu.is_empty() {
        Line::from(Span::styled(
            "Per-core: awaiting sample...",
            Style::default().fg(theme.muted),
        ))
    } else {
        let spans: Vec<Span> = host
            .per_core_cpu
            .iter()
            .take(8)
            .enumerate()
            .map(|(idx, &pct)| {
                Span::styled(
                    format!("C{idx}:{pct:>2.0}% "),
                    Style::default().fg(theme.usage_color(pct)),
                )
            })
            .collect();
        Line::from(spans)
    };
    f.render_widget(Paragraph::new(cores_line), cpu_chunks[2]);

    // Memory & Swap panel
    let mem_pct = host.mem_percent();
    let mem_color = theme.usage_color(mem_pct);
    let mem_block = theme.block(" Host Memory & Swap ", false);
    let mem_inner = mem_block.inner(cols[1]);
    f.render_widget(mem_block, cols[1]);

    let mem_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Min(1),
        ])
        .split(mem_inner);

    let mem_gauge = Gauge::default()
        .ratio((mem_pct / 100.0).clamp(0.0, 1.0))
        .label(format!(
            "RAM {} / {} ({:.1}%)",
            format_bytes(host.mem_used_bytes),
            format_bytes(host.mem_total_bytes),
            mem_pct
        ))
        .gauge_style(Style::default().fg(mem_color));
    f.render_widget(mem_gauge, mem_chunks[0]);

    let swap_pct = if host.swap_total_bytes == 0 {
        0.0
    } else {
        (host.swap_used_bytes as f64 / host.swap_total_bytes as f64) * 100.0
    };
    let swap_gauge = Gauge::default()
        .ratio((swap_pct / 100.0).clamp(0.0, 1.0))
        .label(format!(
            "Swap {} / {}",
            format_bytes(host.swap_used_bytes),
            format_bytes(host.swap_total_bytes),
        ))
        .gauge_style(Style::default().fg(theme.pod));
    f.render_widget(swap_gauge, mem_chunks[1]);

    // Host Network & Disk panel
    let io_block = theme.block(
        format!(
            " Host Net & Storage | Sort: {} ",
            app.dashboard_sort.label()
        ),
        false,
    );
    let disk_pct = host.disk_percent();
    let io_text = vec![
        Line::from(vec![
            Span::styled("Net Rx: ", Style::default().fg(theme.muted)),
            Span::styled(
                format!("{:>9}", format_bytes(host.net_rx_bytes)),
                Style::default().fg(theme.running),
            ),
            Span::styled("  Tx: ", Style::default().fg(theme.muted)),
            Span::styled(
                format!("{:>9}", format_bytes(host.net_tx_bytes)),
                Style::default().fg(theme.accent),
            ),
        ]),
        Line::from(vec![
            Span::styled("Root FS: ", Style::default().fg(theme.muted)),
            Span::styled(
                format!(
                    "{} / {} ({:.1}%)",
                    format_bytes(host.disk_used_bytes),
                    format_bytes(host.disk_total_bytes),
                    disk_pct
                ),
                Style::default().fg(theme.usage_color(disk_pct)),
            ),
        ]),
        Line::from(vec![
            Span::styled("Pods: ", Style::default().fg(theme.muted)),
            Span::styled(
                format!("{}", app.stats_snapshot.pods.len()),
                Style::default().fg(theme.pod).add_modifier(Modifier::BOLD),
            ),
            Span::styled("  Ungrouped: ", Style::default().fg(theme.muted)),
            Span::styled(
                format!("{}", app.stats_snapshot.ungrouped_containers.len()),
                Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
            ),
        ]),
    ];
    f.render_widget(Paragraph::new(io_text).block(io_block), cols[2]);
}

/// Column constraints shared between the dashboard table and mouse hit-testing.
pub const DASHBOARD_COL_WIDTHS: [Constraint; 8] = [
    Constraint::Percentage(24),
    Constraint::Length(10),
    Constraint::Length(8),
    Constraint::Length(17),
    Constraint::Length(17),
    Constraint::Length(17),
    Constraint::Length(6),
    Constraint::Min(10),
];

fn header_cell(
    label: &str,
    col: crate::app::DashboardSort,
    app: &App,
    theme: Theme,
) -> Cell<'static> {
    if app.dashboard_sort == col {
        let arrow = if app.dashboard_sort_desc {
            "▼"
        } else {
            "▲"
        };
        Cell::from(format!("{label} {arrow}")).style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Cell::from(label.to_owned())
    }
}

fn draw_pod_container_table(f: &mut Frame, app: &App, area: Rect, theme: Theme) {
    let header_style = Style::default()
        .fg(theme.warning)
        .add_modifier(Modifier::BOLD);
    let pod_style = Style::default().fg(theme.pod).add_modifier(Modifier::BOLD);

    let header = Row::new(vec![
        header_cell("Pod / Container", DashboardSort::Name, app, theme),
        header_cell("Status", DashboardSort::Status, app, theme),
        header_cell("CPU %", DashboardSort::Cpu, app, theme),
        header_cell("Memory", DashboardSort::Memory, app, theme),
        header_cell("Net Rx / Tx", DashboardSort::Network, app, theme),
        header_cell("Block R / W", DashboardSort::Block, app, theme),
        header_cell("PIDs", DashboardSort::Pids, app, theme),
        header_cell("Volumes", DashboardSort::Volumes, app, theme),
    ])
    .style(header_style)
    .height(1);

    let mut pods: Vec<_> = app
        .stats_snapshot
        .pods
        .iter()
        .filter(|p| {
            crate::app::state::fuzzy_match(&app.filter_query, &p.pod_name)
                || p.containers
                    .iter()
                    .any(|c| crate::app::state::fuzzy_match(&app.filter_query, &c.name))
        })
        .collect();
    sort_pods(&mut pods, app.dashboard_sort, app.dashboard_sort_desc);

    let mut rows: Vec<Row> = Vec::new();
    for pod in pods {
        let collapsed = app.collapsed_pods.contains(&pod.pod_id);
        let marker = if collapsed { "[+]" } else { "[-]" };
        let pod_label = format!("{marker} [POD] {} ({})", pod.pod_name, pod.engine);
        let mem_cell = format_mem_cell(pod.mem_used_bytes, pod.mem_limit_bytes);
        let vols = format_volumes(&pod.volumes);

        rows.push(Row::new(vec![
            Cell::from(pod_label).style(pod_style),
            Cell::from(pod.status.clone())
                .style(Style::default().fg(theme.status_color(&pod.status))),
            Cell::from(format!("{:>5.1}%", pod.cpu_percent))
                .style(Style::default().fg(theme.usage_color(pod.cpu_percent))),
            Cell::from(mem_cell),
            Cell::from(format!(
                "{} / {}",
                format_bytes(pod.net_rx_bytes),
                format_bytes(pod.net_tx_bytes)
            )),
            Cell::from(format!(
                "{} / {}",
                format_bytes(pod.block_read_bytes),
                format_bytes(pod.block_write_bytes)
            )),
            Cell::from(format!("{:>4}", pod.pids)),
            Cell::from(vols).style(Style::default().fg(theme.muted)),
        ]));

        if !collapsed {
            let mut containers: Vec<_> = pod.containers.iter().collect();
            sort_containers(&mut containers, app.dashboard_sort, app.dashboard_sort_desc);
            let count = containers.len();
            for (idx, c) in containers.into_iter().enumerate() {
                let branch = if idx + 1 == count { "└─" } else { "├─" };
                rows.push(container_row(&format!("  {branch} {}", c.name), c, theme));
            }
        }
    }

    if !app.stats_snapshot.ungrouped_containers.is_empty() {
        rows.push(
            Row::new(vec![
                Cell::from("[UNGROUPED CONTAINERS]"),
                Cell::from("-"),
                Cell::from("-"),
                Cell::from("-"),
                Cell::from("-"),
                Cell::from("-"),
                Cell::from("-"),
                Cell::from("-"),
            ])
            .style(
                Style::default()
                    .fg(theme.muted)
                    .add_modifier(Modifier::BOLD),
            ),
        );
        let mut ungrouped: Vec<_> = app
            .stats_snapshot
            .ungrouped_containers
            .iter()
            .filter(|c| crate::app::state::fuzzy_match(&app.filter_query, &c.name))
            .collect();
        sort_containers(&mut ungrouped, app.dashboard_sort, app.dashboard_sort_desc);
        for c in ungrouped {
            rows.push(container_row(
                &format!("  • {} ({})", c.name, c.engine),
                c,
                theme,
            ));
        }
    }

    if rows.is_empty() {
        rows.push(Row::new(vec![
            Cell::from("No active pods or containers. Press 'r' to refresh."),
            Cell::from(""),
            Cell::from(""),
            Cell::from(""),
            Cell::from(""),
            Cell::from(""),
            Cell::from(""),
            Cell::from(""),
        ]));
    }

    let mut table_state = TableState::default();
    if !rows.is_empty() {
        table_state.select(Some(app.dashboard_scroll.min(rows.len().saturating_sub(1))));
    }

    let table = Table::new(rows, DASHBOARD_COL_WIDTHS)
        .header(header)
        .block(theme.block(
            format!(
                " Pods & Containers | Sort: {} (s) | j/k: scroll | Enter/Space: collapse | r: refresh ",
                app.dashboard_sort.label()
            ),
            true,
        ))
        .row_highlight_style(theme.highlight_style());

    f.render_stateful_widget(table, area, &mut table_state);
}

fn container_row(
    label: &str,
    c: &lazypod_core::models::ContainerStats,
    theme: Theme,
) -> Row<'static> {
    Row::new(vec![
        Cell::from(label.to_owned()).style(Style::default().fg(theme.text)),
        Cell::from(c.status.clone()).style(Style::default().fg(theme.status_color(&c.status))),
        Cell::from(format!("{:>5.1}%", c.cpu_percent))
            .style(Style::default().fg(theme.usage_color(c.cpu_percent))),
        Cell::from(format_mem_cell(c.mem_used_bytes, c.mem_limit_bytes)),
        Cell::from(format!(
            "{} / {}",
            format_bytes(c.net_rx_bytes),
            format_bytes(c.net_tx_bytes)
        )),
        Cell::from(format!(
            "{} / {}",
            format_bytes(c.block_read_bytes),
            format_bytes(c.block_write_bytes)
        )),
        Cell::from(format!("{:>4}", c.pids)),
        Cell::from(format_volumes(&c.volumes)).style(Style::default().fg(theme.muted)),
    ])
}

#[cfg(test)]
#[path = "dashboard_tests.rs"]
mod tests;
