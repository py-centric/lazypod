// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Left-hand resource list panels with PyCentric Obsidian Dark theming,
//! fuzzy search, resource sizes, and orphaned volume/network/image badges.

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{List, ListItem, ListState},
    Frame,
};

use crate::app::{state::fuzzy_match, App, Tab};
use crate::ui::dashboard_format::format_bytes;
use crate::ui::theme::Theme;

/// Render all 6 resource panels in the left column.
pub fn draw_panels(f: &mut Frame, app: &mut App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(17),
            Constraint::Percentage(17),
            Constraint::Percentage(17),
            Constraint::Percentage(17),
            Constraint::Percentage(16),
            Constraint::Percentage(16),
        ])
        .split(area);

    let panels = [
        prepare_running_list(app),
        prepare_stopped_list(app),
        prepare_image_list(app),
        prepare_volume_list(app),
        prepare_network_list(app),
        prepare_pods_list(app),
    ];

    for (idx, (list, mut state)) in panels.into_iter().enumerate() {
        f.render_stateful_widget(list, chunks[idx], &mut state);
    }
}

fn matches_filter(app: &App, text: &str) -> bool {
    fuzzy_match(&app.filter_query, text)
}

fn container_mem_bytes(app: &App, engine: &str, id: &str, name: &str) -> Option<u64> {
    let trimmed = name.trim_start_matches('/');
    app.stats_snapshot
        .pods
        .iter()
        .flat_map(|p| p.containers.iter())
        .chain(app.stats_snapshot.ungrouped_containers.iter())
        .find(|s| {
            s.engine == engine
                && s.mem_used_bytes > 0
                && (s.id == id
                    || id.starts_with(&s.id)
                    || s.id.starts_with(id)
                    || s.name.trim_start_matches('/') == trimmed)
        })
        .map(|s| s.mem_used_bytes)
}

fn build_panel_list(
    items: Vec<ListItem<'static>>,
    title: String,
    active: bool,
    selected_index: usize,
    theme: Theme,
) -> (List<'static>, ListState) {
    let is_empty = items.is_empty();
    let list = List::new(items)
        .block(theme.block(title, active))
        .highlight_style(theme.highlight_style());

    let mut state = ListState::default();
    if active && !is_empty {
        state.select(Some(selected_index));
    }
    (list, state)
}

#[must_use]
pub fn prepare_running_list(app: &App) -> (List<'static>, ListState) {
    let theme = Theme::current();
    let items: Vec<ListItem> = app
        .running
        .iter()
        .filter_map(|c| {
            let names = c.get_names();
            let name = names.first().map_or("Unknown", String::as_str);
            let short_id = &c.id[..std::cmp::min(12, c.id.len())];
            let mem_tag = container_mem_bytes(app, &c.engine, &c.id, name)
                .map(|b| format!(" [{}]", format_bytes(b)))
                .unwrap_or_default();
            let label = format!("{name} ({short_id}){mem_tag}");
            matches_filter(app, &label).then(|| {
                ListItem::new(Line::from(vec![
                    theme.engine_badge(&c.engine),
                    Span::styled("● ", Style::default().fg(theme.running)),
                    Span::styled(label, Style::default().fg(theme.text)),
                ]))
            })
        })
        .collect();

    let count = items.len();
    let active = matches!(app.active_tab, Tab::Running) && !app.logs_focused;
    build_panel_list(
        items,
        format!(" Running ({count}) "),
        active,
        app.selected_index,
        theme,
    )
}

#[must_use]
pub fn prepare_stopped_list(app: &App) -> (List<'static>, ListState) {
    let theme = Theme::current();
    let items: Vec<ListItem> = app
        .stopped
        .iter()
        .filter_map(|c| {
            let names = c.get_names();
            let name = names.first().map_or("Unknown", String::as_str);
            let short_id = &c.id[..std::cmp::min(12, c.id.len())];
            let label = format!("{name} ({short_id})");
            matches_filter(app, &label).then(|| {
                ListItem::new(Line::from(vec![
                    theme.engine_badge(&c.engine),
                    Span::styled("○ ", Style::default().fg(theme.stopped)),
                    Span::styled(label, Style::default().fg(theme.muted)),
                ]))
            })
        })
        .collect();

    let count = items.len();
    let active = matches!(app.active_tab, Tab::Stopped) && !app.logs_focused;
    build_panel_list(
        items,
        format!(" Stopped ({count}) "),
        active,
        app.selected_index,
        theme,
    )
}

#[must_use]
pub fn prepare_image_list(app: &App) -> (List<'static>, ListState) {
    let theme = Theme::current();
    let filtered = app.get_filtered_images();
    let items: Vec<ListItem> = filtered
        .iter()
        .filter_map(|img| {
            let names = img.get_names();
            let base = names.first().map_or_else(
                || img.id[..std::cmp::min(12, img.id.len())].to_string(),
                Clone::clone,
            );
            let size_str = img.get_size_str();
            let size_tag = if size_str.is_empty() || size_str == "0 B" {
                String::new()
            } else {
                format!(" [{size_str}]")
            };
            let display_name = if img.is_dangling() {
                format!("{base}{size_tag} [dangling]")
            } else {
                format!("{base}{size_tag}")
            };
            matches_filter(app, &display_name).then(|| {
                ListItem::new(Line::from(vec![
                    theme.engine_badge(&img.engine),
                    Span::styled(display_name, Style::default().fg(theme.text)),
                ]))
            })
        })
        .collect();

    let count = items.len();
    let total = app.images.len();
    let title = if app.filter_dangling_images || app.filter_orphaned {
        format!(" Images [Dangling] ({count}/{total}) ")
    } else {
        format!(" Images ({count}) ")
    };
    let active = matches!(app.active_tab, Tab::Images) && !app.logs_focused;
    build_panel_list(items, title, active, app.selected_index, theme)
}

#[must_use]
pub fn prepare_volume_list(app: &App) -> (List<'static>, ListState) {
    let theme = Theme::current();
    let items: Vec<ListItem> = app
        .volumes
        .iter()
        .filter(|v| !app.filter_orphaned || app.is_volume_orphaned(v))
        .filter(|v| matches_filter(app, &v.name))
        .map(|v| {
            let size_tag = app
                .volume_sizes
                .get(&v.name)
                .map(|&b| format!(" [{}]", format_bytes(b)))
                .unwrap_or_default();
            let orphan_tag = if app.is_volume_orphaned(v) {
                " [orphaned]"
            } else {
                ""
            };
            let mut spans = vec![
                theme.engine_badge(&v.engine),
                Span::styled(
                    format!("{}{size_tag}", v.name),
                    Style::default().fg(theme.text),
                ),
            ];
            if !orphan_tag.is_empty() {
                spans.push(Span::styled(orphan_tag, Style::default().fg(theme.warning)));
            }
            ListItem::new(Line::from(spans))
        })
        .collect();

    let count = items.len();
    let title = if app.filter_orphaned {
        format!(" Volumes [Orphaned] ({count}/{}) ", app.volumes.len())
    } else {
        format!(" Volumes ({count}) ")
    };
    let active = matches!(app.active_tab, Tab::Volumes) && !app.logs_focused;
    build_panel_list(items, title, active, app.selected_index, theme)
}

#[must_use]
pub fn prepare_network_list(app: &App) -> (List<'static>, ListState) {
    let theme = Theme::current();
    let items: Vec<ListItem> = app
        .networks
        .iter()
        .filter(|n| !app.filter_orphaned || app.is_network_orphaned(n))
        .filter(|n| matches_filter(app, &n.name))
        .map(|n| {
            let orphan_tag = if app.is_network_orphaned(n) {
                " [orphaned]"
            } else {
                ""
            };
            let mut spans = vec![
                theme.engine_badge(&n.engine),
                Span::styled(n.name.clone(), Style::default().fg(theme.text)),
            ];
            if !orphan_tag.is_empty() {
                spans.push(Span::styled(orphan_tag, Style::default().fg(theme.warning)));
            }
            ListItem::new(Line::from(spans))
        })
        .collect();

    let count = items.len();
    let title = if app.filter_orphaned {
        format!(" Networks [Orphaned] ({count}/{}) ", app.networks.len())
    } else {
        format!(" Networks ({count}) ")
    };
    let active = matches!(app.active_tab, Tab::Networks) && !app.logs_focused;
    build_panel_list(items, title, active, app.selected_index, theme)
}

#[must_use]
pub fn prepare_pods_list(app: &App) -> (List<'static>, ListState) {
    let theme = Theme::current();
    let items: Vec<ListItem> = app
        .pods
        .iter()
        .filter_map(|p| {
            let label = format!("{} ({})", p.name, p.status);
            matches_filter(app, &label).then(|| {
                ListItem::new(Line::from(vec![
                    theme.engine_badge(&p.engine),
                    Span::styled(p.name.clone(), Style::default().fg(theme.pod)),
                    Span::styled(
                        format!(" ({})", p.status),
                        Style::default().fg(theme.status_color(&p.status)),
                    ),
                ]))
            })
        })
        .collect();

    let count = items.len();
    let active = matches!(app.active_tab, Tab::Pods) && !app.logs_focused;
    build_panel_list(
        items,
        format!(" Pods ({count}) "),
        active,
        app.selected_index,
        theme,
    )
}
