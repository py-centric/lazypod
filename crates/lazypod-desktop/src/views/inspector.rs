// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Right-hand Inspector & Colorized Logs drawer for selected resources.

use gpui::{div, prelude::*, px, Context, IntoElement, SharedString};

use super::inspector_config::push_inspect_config_rows;
use crate::app::LazypodDesktop;
use crate::state::{format_bytes, fuzzy_match, SelectedItem};
use crate::theme;

/// Render the right-hand inspector drawer when a resource is selected.
#[allow(clippy::too_many_lines)]
pub fn render_inspector(
    app: &LazypodDesktop,
    cx: &mut Context<LazypodDesktop>,
) -> impl IntoElement {
    let st = &app.state;
    let mut detail_rows: Vec<gpui::AnyElement> = Vec::new();
    let mut show_logs = false;

    match &st.selected {
        Some(SelectedItem::Container(cid)) => {
            show_logs = true;
            if let Some(c) = st
                .running
                .iter()
                .chain(st.stopped.iter())
                .find(|c| &c.id == cid)
            {
                let cname = c.get_names().into_iter().next().unwrap_or_default();
                detail_rows.push(kv("Name", cname.clone(), theme::text()));
                detail_rows.push(kv("ID", c.id.clone(), theme::muted()));
                detail_rows.push(kv("Image", c.image.clone(), theme::text()));
                detail_rows.push(kv(
                    "Status",
                    c.get_status_str(),
                    theme::status_color(&c.get_status_str()),
                ));
                detail_rows.push(kv("Engine", c.engine.clone(), theme::pod()));
                let ports = c.get_port_strings();
                if !ports.is_empty() {
                    detail_rows.push(kv("Ports", ports.join(", "), theme::running()));
                }
                if let Some(stats) = st.find_container_stats(&c.engine, &c.id, &cname) {
                    detail_rows.push(kv(
                        "CPU",
                        format!("{:.1}%", stats.cpu_percent),
                        theme::usage_color(stats.cpu_percent),
                    ));
                    detail_rows.push(kv(
                        "Memory",
                        format!(
                            "{} / {} ({:.1}%)",
                            format_bytes(stats.mem_used_bytes),
                            format_bytes(stats.mem_limit_bytes),
                            stats.mem_percent
                        ),
                        theme::usage_color(stats.mem_percent),
                    ));
                    detail_rows.push(kv(
                        "Net I/O",
                        format!(
                            "{} / {}",
                            format_bytes(stats.net_rx_bytes),
                            format_bytes(stats.net_tx_bytes)
                        ),
                        theme::running(),
                    ));
                    detail_rows.push(kv(
                        "Block I/O",
                        format!(
                            "{} / {}",
                            format_bytes(stats.block_read_bytes),
                            format_bytes(stats.block_write_bytes)
                        ),
                        theme::warning(),
                    ));
                    detail_rows.push(kv("PIDs", format!("{}", stats.pids), theme::text()));
                }
            }
        }
        Some(SelectedItem::Pod(pid)) => {
            show_logs = true;
            if let Some(p) = st.pods.iter().find(|p| &p.id == pid) {
                detail_rows.push(kv("Pod", p.name.clone(), theme::pod()));
                detail_rows.push(kv("ID", p.id.clone(), theme::muted()));
                detail_rows.push(kv(
                    "Status",
                    p.status.clone(),
                    theme::status_color(&p.status),
                ));
                detail_rows.push(kv("Engine", p.engine.clone(), theme::pod()));
                if let Some(ps) = st.stats_snapshot.pods.iter().find(|ps| &ps.pod_id == pid) {
                    detail_rows.push(kv(
                        "CPU",
                        format!("{:.1}%", ps.cpu_percent),
                        theme::usage_color(ps.cpu_percent),
                    ));
                    detail_rows.push(kv("Memory", format_bytes(ps.mem_used_bytes), theme::text()));
                }
            }
        }
        Some(SelectedItem::Image(iid)) => {
            if let Some(img) = st.images.iter().find(|i| &i.id == iid) {
                detail_rows.push(kv("Tags", img.get_names().join(", "), theme::text()));
                detail_rows.push(kv("ID", img.id.clone(), theme::muted()));
                detail_rows.push(kv("Size", img.get_size_str(), theme::warning()));
                detail_rows.push(kv("Engine", img.engine.clone(), theme::pod()));
            }
        }
        Some(SelectedItem::Volume(vname)) => {
            if let Some(v) = st.volumes.iter().find(|v| &v.name == vname) {
                let size_str = st
                    .volume_sizes
                    .get(&v.name)
                    .map_or_else(|| "Measuring...".to_owned(), |&b| format_bytes(b));
                let users = st.volume_users(&v.name);
                detail_rows.push(kv("Volume", v.name.clone(), theme::text()));
                detail_rows.push(kv("Size", size_str, theme::warning()));
                detail_rows.push(kv("Mountpoint", v.mountpoint.clone(), theme::muted()));
                if users.is_empty() {
                    detail_rows.push(kv(
                        "Used by",
                        "None (Orphaned)".to_owned(),
                        theme::warning(),
                    ));
                } else {
                    for u in users {
                        detail_rows.push(kv("Used by", u, theme::running()));
                    }
                }
            }
        }
        Some(SelectedItem::Network(nid)) => {
            if let Some(n) = st.networks.iter().find(|n| &n.id == nid) {
                let users = st.network_users(&n.name);
                detail_rows.push(kv("Network", n.name.clone(), theme::text()));
                detail_rows.push(kv("Driver", n.driver.clone(), theme::muted()));
                if users.is_empty() {
                    let msg = if st.is_network_orphaned(n) {
                        "None (Orphaned)"
                    } else {
                        "None (Built-in)"
                    };
                    detail_rows.push(kv("Used by", msg.to_owned(), theme::warning()));
                } else {
                    for u in users {
                        detail_rows.push(kv("Used by", u, theme::running()));
                    }
                }
            }
        }
        None => {
            detail_rows.push(
                div()
                    .text_xs()
                    .text_color(theme::muted())
                    .child("Select any container, pod, image, volume, or network to inspect details and live usage.")
                    .into_any_element(),
            );
        }
    }

    let log_lines: Vec<_> = st
        .logs
        .iter()
        .filter(|l| fuzzy_match(&st.search_query, l))
        .enumerate()
        .map(|(i, line)| {
            let lower = line.to_ascii_lowercase();
            let color = if lower.contains("error")
                || lower.contains("fatal")
                || line.contains(" 500 ")
            {
                theme::stopped()
            } else if lower.contains("warn") || line.contains(" 404 ") || line.contains(" 403 ") {
                theme::warning()
            } else if line.contains(" 200 ") || lower.contains("info") || lower.contains("ready") {
                theme::running()
            } else {
                theme::text()
            };
            div()
                .id(SharedString::from(format!("log-{i}")))
                .text_xs()
                .text_color(color)
                .child(line.clone())
        })
        .collect();

    if st.selected.is_some() {
        push_inspect_config_rows(
            st.inspect_json.as_ref(),
            st.inspect_raw.as_ref(),
            &mut detail_rows,
        );
    } else {
        detail_rows.push(
            div()
                .p_3()
                .rounded_md()
                .bg(theme::bg_base())
                .border_1()
                .border_color(theme::border())
                .text_xs()
                .text_color(theme::muted())
                .child("Select any Pod, Container, Image, Volume, Network, or Graph node to inspect its configuration, resource usage, and live logs.")
                .into_any_element(),
        );
    }

    div()
        .w(px(st.inspector_width))
        .h_full()
        .flex()
        .flex_col()
        .border_l_1()
        .border_color(theme::border())
        .bg(theme::bg_surface())
        .p_3()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_shrink_0()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::accent())
                        .child("INSPECTOR & CONFIG"),
                )
                .when(st.selected.is_some(), |hdr| {
                    hdr.child(
                        div()
                            .id("inspector-close")
                            .px_1p5()
                            .py_0p5()
                            .rounded_sm()
                            .bg(theme::bg_elevated())
                            .hover(|s| s.text_color(theme::text()))
                            .text_xs()
                            .text_color(theme::muted())
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _ev, _win, cx| {
                                this.state.selected = None;
                                this.state.inspect_json = None;
                                this.state.inspect_raw = None;
                                cx.notify();
                            }))
                            .child("✕"),
                    )
                }),
        )
        .child(
            div()
                .id("inspector-details-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .gap_1()
                .overflow_y_scroll()
                .children(detail_rows),
        )
        .when(show_logs, |col| {
            col.child(
                div()
                    .flex()
                    .flex_col()
                    .h(px(220.0))
                    .gap_1()
                    .overflow_hidden()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::accent())
                            .child("LIVE LOGS"),
                    )
                    .child(
                        div()
                            .id("inspector-logs-scroll")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .p_2()
                            .rounded_md()
                            .bg(theme::bg_base())
                            .border_1()
                            .border_color(theme::border())
                            .overflow_y_scroll()
                            .children(log_lines),
                    ),
            )
        })
}

fn kv(label: &'static str, value: String, color: gpui::Rgba) -> gpui::AnyElement {
    div()
        .flex()
        .gap_2()
        .text_xs()
        .child(div().w(px(80.0)).text_color(theme::muted()).child(label))
        .child(div().flex_1().text_color(color).child(value))
        .into_any_element()
}
