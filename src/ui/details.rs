// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Right-hand Details and Logs panels with PyCentric Obsidian Dark theming
//! and live per-container / per-pod resource usage display.

use lazypod_core::models::ContainerStats;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph, Wrap},
    Frame,
};

use crate::app::{App, Tab};
use crate::ui::dashboard_format::format_bytes;
use crate::ui::theme::Theme;

/// Render the Details (top 40%) and Logs/History (bottom 60%) panels.
#[allow(clippy::too_many_lines)]
pub fn draw_details(f: &mut Frame, app: &mut App, area: Rect) {
    let theme = Theme::current();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);

    let info_block = theme.block(" Details ", false);
    let info_lines = build_details_lines(app, theme);

    let p = Paragraph::new(info_lines)
        .block(info_block)
        .wrap(Wrap { trim: true });
    f.render_widget(p, chunks[0]);

    if matches!(app.active_tab, Tab::Images) {
        let history_block = theme.block(" Image History / Layers ", false);
        let history_items: Vec<ListItem> = if app.image_history.is_empty() {
            vec![ListItem::new(Span::styled(
                "No image history available or loading...",
                Style::default().fg(theme.muted),
            ))]
        } else {
            app.image_history
                .iter()
                .map(|l| ListItem::new(Span::styled(l.clone(), Style::default().fg(theme.text))))
                .collect()
        };
        f.render_widget(List::new(history_items).block(history_block), chunks[1]);
    } else {
        let log_title = if app.logs_focused {
            " Logs [FOCUSED] (j/k: scroll, /: fuzzy filter, y/c: copy, x: exec, Esc/h: back) "
        } else {
            " Logs (l/click to focus, /: filter) "
        };
        let logs_block = theme.block(log_title, app.logs_focused);

        let log_items: Vec<ListItem> = if app.container_logs.is_empty() {
            vec![ListItem::new(Span::styled(
                "No logs available or not applicable.",
                Style::default().fg(theme.muted),
            ))]
        } else {
            app.container_logs
                .iter()
                .filter(|l| crate::app::state::fuzzy_match(&app.filter_query, l))
                .map(|l| ListItem::new(colorize_log_line(l, theme)))
                .collect()
        };

        let logs_list = List::new(log_items)
            .block(logs_block)
            .highlight_style(theme.highlight_style());

        f.render_stateful_widget(logs_list, chunks[1], &mut app.logs_state);
    }
}

fn kv_line(
    key: &str,
    value: impl Into<String>,
    val_color: ratatui::style::Color,
    theme: Theme,
) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("{key}: "),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(value.into(), Style::default().fg(val_color)),
    ])
}

fn find_container_stats<'a>(
    app: &'a App,
    engine: &str,
    id: &str,
    name: &str,
) -> Option<&'a ContainerStats> {
    let trimmed = name.trim_start_matches('/');
    let all_pod_containers = app
        .stats_snapshot
        .pods
        .iter()
        .flat_map(|p| p.containers.iter());
    let all = all_pod_containers.chain(app.stats_snapshot.ungrouped_containers.iter());
    all.into_iter().find(|s| {
        s.engine == engine
            && (s.id == id
                || id.starts_with(&s.id)
                || s.id.starts_with(id)
                || s.name.trim_start_matches('/') == trimmed)
    })
}

fn append_stats_lines(lines: &mut Vec<Line<'static>>, s: &ContainerStats, theme: Theme) {
    let mem_str = if s.mem_limit_bytes > 0 {
        format!(
            "{} / {} ({:.1}%)",
            format_bytes(s.mem_used_bytes),
            format_bytes(s.mem_limit_bytes),
            s.mem_percent
        )
    } else {
        format_bytes(s.mem_used_bytes)
    };
    lines.push(Line::from(vec![
        Span::styled(
            "Resources: ",
            Style::default().fg(theme.pod).add_modifier(Modifier::BOLD),
        ),
        Span::styled("CPU ", Style::default().fg(theme.muted)),
        Span::styled(
            format!("{:.1}%", s.cpu_percent),
            Style::default()
                .fg(theme.usage_color(s.cpu_percent))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  |  Mem ", Style::default().fg(theme.muted)),
        Span::styled(
            mem_str,
            Style::default().fg(theme.usage_color(s.mem_percent)),
        ),
        Span::styled("  |  PIDs ", Style::default().fg(theme.muted)),
        Span::styled(format!("{}", s.pids), Style::default().fg(theme.text)),
    ]));
    lines.push(Line::from(vec![
        Span::styled(
            "I/O: ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Net ", Style::default().fg(theme.muted)),
        Span::styled(
            format!(
                "{} / {}",
                format_bytes(s.net_rx_bytes),
                format_bytes(s.net_tx_bytes)
            ),
            Style::default().fg(theme.running),
        ),
        Span::styled("  |  Block ", Style::default().fg(theme.muted)),
        Span::styled(
            format!(
                "{} / {}",
                format_bytes(s.block_read_bytes),
                format_bytes(s.block_write_bytes)
            ),
            Style::default().fg(theme.warning),
        ),
    ]));
}

fn build_container_details(
    app: &App,
    c: &lazypod_core::models::Container,
    theme: Theme,
    show_stats: bool,
) -> Vec<Line<'static>> {
    let status = c.get_status_str();
    let mut lines = vec![
        kv_line("ID", &c.id, theme.text, theme),
        kv_line("Image", &c.image, theme.text, theme),
        kv_line("Command", c.get_command(), theme.muted, theme),
        kv_line("Status", &status, theme.status_color(&status), theme),
        kv_line("Engine", &c.engine, theme.podman, theme),
    ];
    let ports = c.get_port_strings();
    if !ports.is_empty() {
        lines.push(kv_line("Ports", ports.join(", "), theme.running, theme));
    }
    if show_stats {
        let cname = c.get_names().into_iter().next().unwrap_or_default();
        if let Some(stats) = find_container_stats(app, &c.engine, &c.id, &cname) {
            append_stats_lines(&mut lines, stats, theme);
        } else {
            lines.push(kv_line(
                "Resources",
                "Collecting live stats... (press r or b)",
                theme.muted,
                theme,
            ));
        }
    }
    lines
}

fn build_details_lines(app: &App, theme: Theme) -> Vec<Line<'static>> {
    match app.active_tab {
        Tab::Running => app
            .running
            .get(app.selected_index)
            .map(|c| build_container_details(app, c, theme, true)),
        Tab::Stopped => app
            .stopped
            .get(app.selected_index)
            .map(|c| build_container_details(app, c, theme, false)),
        Tab::Images => app.get_filtered_images().get(app.selected_index).map(|i| {
            let mut lines = vec![
                kv_line("ID", &i.id, theme.text, theme),
                kv_line("Tags", i.get_names().join(", "), theme.text, theme),
                kv_line("Size", i.get_size_str(), theme.warning, theme),
                kv_line("Created", i.get_created_str(), theme.muted, theme),
                kv_line("Engine", &i.engine, theme.podman, theme),
            ];
            if i.is_dangling() {
                lines.push(kv_line("Dangling", "Yes", theme.warning, theme));
            }
            lines
        }),
        Tab::Volumes => app.volumes.get(app.selected_index).map(|v| {
            let size_str = app
                .volume_sizes
                .get(&v.name)
                .map_or_else(|| "Measuring...".to_owned(), |&b| format_bytes(b));
            let users = app.volume_users(&v.name);
            let mut lines = vec![
                kv_line("Name", &v.name, theme.text, theme),
                kv_line("Size", size_str, theme.warning, theme),
                kv_line("Driver", &v.driver, theme.muted, theme),
                kv_line("Mountpoint", &v.mountpoint, theme.text, theme),
                kv_line("Engine", &v.engine, theme.podman, theme),
            ];
            append_used_by_lines(&mut lines, &users, true, theme);
            lines
        }),
        Tab::Networks => app.networks.get(app.selected_index).map(|n| {
            let users = app.network_users(&n.name);
            let is_orphan = app.is_network_orphaned(n);
            let mut lines = vec![
                kv_line("Name", &n.name, theme.text, theme),
                kv_line("ID", &n.id, theme.muted, theme),
                kv_line("Driver", &n.driver, theme.text, theme),
                kv_line("Engine", &n.engine, theme.podman, theme),
            ];
            append_used_by_lines(&mut lines, &users, is_orphan, theme);
            lines
        }),
        Tab::Pods => app.pods.get(app.selected_index).map(|p| {
            let mut lines = vec![
                kv_line("Name", &p.name, theme.pod, theme),
                kv_line("ID", &p.id, theme.muted, theme),
                kv_line("Status", &p.status, theme.status_color(&p.status), theme),
                kv_line("Created", p.get_created_str(), theme.muted, theme),
                kv_line("Engine", &p.engine, theme.podman, theme),
            ];
            if let Some(pod_stats) = app.stats_snapshot.pods.iter().find(|ps| ps.pod_id == p.id) {
                lines.push(Line::from(vec![
                    Span::styled(
                        "Resources: ",
                        Style::default().fg(theme.pod).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(
                            "CPU {:.1}%  |  Mem {}  |  PIDs {}",
                            pod_stats.cpu_percent,
                            format_bytes(pod_stats.mem_used_bytes),
                            pod_stats.pids
                        ),
                        Style::default().fg(theme.usage_color(pod_stats.cpu_percent)),
                    ),
                ]));
            }
            lines.push(kv_line("Containers", "", theme.accent, theme));
            if p.containers.is_empty() {
                lines.push(Line::from(Span::styled(
                    "  None",
                    Style::default().fg(theme.muted),
                )));
            } else {
                for c in &p.containers {
                    let status = c.get_status_str();
                    lines.push(Line::from(vec![
                        Span::styled(
                            format!(
                                "  {} [{}] ",
                                c.get_name(),
                                &c.id[..std::cmp::min(12, c.id.len())]
                            ),
                            Style::default().fg(theme.text),
                        ),
                        Span::styled(
                            status.clone(),
                            Style::default().fg(theme.status_color(&status)),
                        ),
                    ]));
                }
            }
            let all_ports: Vec<String> = app
                .running
                .iter()
                .chain(app.stopped.iter())
                .filter(|c| c.pod_id.as_deref() == Some(&p.id))
                .flat_map(lazypod_core::models::Container::get_port_strings)
                .collect();
            if !all_ports.is_empty() {
                lines.push(kv_line("Ports", all_ports.join(", "), theme.running, theme));
            }
            lines
        }),
    }
    .unwrap_or_else(|| {
        vec![Line::from(Span::styled(
            "Nothing selected.",
            Style::default().fg(theme.muted),
        ))]
    })
}

fn colorize_log_line(line: &str, theme: Theme) -> Line<'static> {
    if theme.no_color {
        return Line::from(line.to_owned());
    }
    let lower = line.to_ascii_lowercase();
    let color = if lower.contains("error")
        || lower.contains("fatal")
        || lower.contains("panic")
        || line.contains(" 500 ")
        || line.contains(" 502 ")
        || line.contains(" 503 ")
    {
        theme.stopped
    } else if lower.contains("warn")
        || line.contains(" 404 ")
        || line.contains(" 403 ")
        || line.contains(" 401 ")
    {
        theme.warning
    } else if line.contains(" 200 ")
        || line.contains(" 201 ")
        || lower.contains("info")
        || lower.contains("ready")
    {
        theme.running
    } else if line.contains("GET ")
        || line.contains("POST ")
        || line.contains("PUT ")
        || line.contains("DELETE ")
    {
        theme.accent
    } else {
        theme.text
    };
    Line::from(Span::styled(line.to_owned(), Style::default().fg(color)))
}

fn append_used_by_lines(
    lines: &mut Vec<Line<'static>>,
    users: &[String],
    is_orphan: bool,
    theme: Theme,
) {
    if users.is_empty() {
        let label = if is_orphan {
            "None (Orphaned - press P to prune)"
        } else {
            "None (Built-in)"
        };
        let color = if is_orphan {
            theme.warning
        } else {
            theme.muted
        };
        lines.push(kv_line("Used by", label, color, theme));
    } else {
        lines.push(kv_line("Used by", "", theme.accent, theme));
        for user in users {
            lines.push(Line::from(Span::styled(
                format!("  • {user}"),
                Style::default().fg(theme.running),
            )));
        }
    }
}
