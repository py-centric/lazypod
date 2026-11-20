// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Unified btop/btm-style GPUI Resource Monitor (Host + Per-Pod -> Per-Container).

use gpui::{div, prelude::*, px, Context, SharedString};

use super::dashboard_widgets::{container_stats_row, metric_card, sort_header};
use crate::app::LazypodDesktop;
use crate::state::{format_bytes, fuzzy_match, SelectedItem, SortCol};
use crate::theme;

/// Render the Host System Overview + clickable sortable Pod/Container resource table.
#[allow(clippy::too_many_lines)]
pub fn render_dashboard(
    app: &LazypodDesktop,
    cx: &mut Context<LazypodDesktop>,
) -> impl IntoElement {
    let st = &app.state;
    let host = &st.stats_snapshot.host;

    let mut total_cpu = 0.0_f64;
    let mut total_mem_used = 0_u64;
    let mut total_mem_limit = 0_u64;
    let mut total_net_rx = 0_u64;
    let mut total_net_tx = 0_u64;
    let mut total_blk_r = 0_u64;
    let mut total_blk_w = 0_u64;
    let mut total_pids = 0_u64;
    let mut top_consumers: Vec<(String, f64)> = Vec::new();

    for pod in &st.stats_snapshot.pods {
        total_cpu += pod.cpu_percent;
        total_mem_used = total_mem_used.saturating_add(pod.mem_used_bytes);
        total_mem_limit = total_mem_limit.saturating_add(pod.mem_limit_bytes);
        total_net_rx = total_net_rx.saturating_add(pod.net_rx_bytes);
        total_net_tx = total_net_tx.saturating_add(pod.net_tx_bytes);
        total_blk_r = total_blk_r.saturating_add(pod.block_read_bytes);
        total_blk_w = total_blk_w.saturating_add(pod.block_write_bytes);
        total_pids = total_pids.saturating_add(pod.pids);
        top_consumers.push((pod.pod_name.clone(), pod.cpu_percent));
    }
    for c in &st.stats_snapshot.ungrouped_containers {
        total_cpu += c.cpu_percent;
        total_mem_used = total_mem_used.saturating_add(c.mem_used_bytes);
        total_mem_limit = total_mem_limit.saturating_add(c.mem_limit_bytes);
        total_net_rx = total_net_rx.saturating_add(c.net_rx_bytes);
        total_net_tx = total_net_tx.saturating_add(c.net_tx_bytes);
        total_blk_r = total_blk_r.saturating_add(c.block_read_bytes);
        total_blk_w = total_blk_w.saturating_add(c.block_write_bytes);
        total_pids = total_pids.saturating_add(c.pids);
        top_consumers.push((c.name.clone(), c.cpu_percent));
    }
    top_consumers.sort_by(|a, b| b.1.total_cmp(&a.1));

    #[allow(clippy::cast_precision_loss)]
    let cpu_cap_pct = if host.cpu_cores > 0 {
        (total_cpu / ((host.cpu_cores as f64) * 100.0)) * 100.0
    } else {
        total_cpu.min(100.0)
    };
    let mem_cap = if total_mem_limit > 0 {
        total_mem_limit
    } else {
        host.mem_total_bytes
    };
    #[allow(clippy::cast_precision_loss)]
    let mem_pct = if mem_cap == 0 {
        0.0
    } else {
        (total_mem_used as f64 / mem_cap as f64) * 100.0
    };
    let total_vol_bytes: u64 = st.volume_sizes.values().sum();
    let total_io = total_net_rx.saturating_add(total_net_tx);
    #[allow(clippy::cast_precision_loss)]
    let io_bar_pct = if total_io == 0 {
        0.0
    } else {
        ((total_io as f64).log10() * 10.0).clamp(5.0, 100.0)
    };

    let top_chips: Vec<_> = top_consumers
        .into_iter()
        .take(6)
        .map(|(name, pct)| {
            div()
                .px_2()
                .py_0p5()
                .rounded_sm()
                .bg(theme::bg_base())
                .text_xs()
                .text_color(theme::usage_color(pct))
                .child(format!("{name}: {pct:.1}%"))
        })
        .collect();

    let host_row = div()
        .flex()
        .gap_3()
        .w_full()
        .child(
            metric_card(
                format!("Containers & Pods CPU ({} cores host)", host.cpu_cores),
                format!("{total_cpu:.1}%"),
                format!(
                    "{} pods  |  {} running / {} containers",
                    st.stats_snapshot.pods.len(),
                    st.running.len(),
                    st.running.len() + st.stopped.len()
                ),
                cpu_cap_pct,
                theme::usage_color(total_cpu),
            )
            .child(div().flex().flex_wrap().gap_1().mt_1().children(top_chips)),
        )
        .child(metric_card(
            "Containers & Pods Memory".to_owned(),
            format!(
                "{} / {} ({mem_pct:.1}%)",
                format_bytes(total_mem_used),
                format_bytes(mem_cap)
            ),
            format!(
                "Total PIDs: {total_pids}  |  {}",
                if total_mem_limit > 0 {
                    "vs container limits"
                } else {
                    "vs host RAM"
                }
            ),
            mem_pct,
            theme::usage_color(mem_pct),
        ))
        .child(metric_card(
            "Containers & Pods I/O & Volumes".to_owned(),
            format!(
                "Rx {}  |  Tx {}",
                format_bytes(total_net_rx),
                format_bytes(total_net_tx)
            ),
            format!(
                "Block {} / {}  |  Vols {}",
                format_bytes(total_blk_r),
                format_bytes(total_blk_w),
                format_bytes(total_vol_bytes)
            ),
            io_bar_pct,
            theme::accent(),
        ));

    let header_row = div()
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .px_3()
        .py_2()
        .bg(theme::bg_elevated())
        .border_b_1()
        .border_color(theme::border())
        .text_xs()
        .font_weight(gpui::FontWeight::BOLD)
        .child(div().flex_1().min_w(px(160.0)).child(sort_header(
            "Pod / Container",
            SortCol::Name,
            px(160.0),
            app,
            cx,
        )))
        .child(sort_header("Status", SortCol::Status, px(80.0), app, cx))
        .child(sort_header("CPU %", SortCol::Cpu, px(68.0), app, cx))
        .child(sort_header("Memory", SortCol::Memory, px(132.0), app, cx))
        .child(sort_header(
            "Net Rx / Tx",
            SortCol::Network,
            px(120.0),
            app,
            cx,
        ))
        .child(sort_header(
            "Block R / W",
            SortCol::Block,
            px(120.0),
            app,
            cx,
        ))
        .child(sort_header("PIDs", SortCol::Pids, px(48.0), app, cx))
        .child(sort_header("Volumes", SortCol::Volumes, px(110.0), app, cx));

    let mut pods: Vec<_> = st
        .stats_snapshot
        .pods
        .iter()
        .filter(|p| {
            fuzzy_match(&st.search_query, &p.pod_name)
                || p.containers
                    .iter()
                    .any(|c| fuzzy_match(&st.search_query, &c.name))
        })
        .collect();
    st.sort_pods(&mut pods);

    let mut table_rows = Vec::new();
    for pod in pods {
        let pod_id = pod.pod_id.clone();
        let pod_engine = pod.engine.clone();
        let pod_selected = st.selected.as_ref() == Some(&SelectedItem::Pod(pod_id.clone()));
        let collapsed = st.collapsed_pods.contains(&pod_id);
        let marker = if collapsed { "[+]" } else { "[-]" };
        let mem_str = if pod.mem_limit_bytes > 0 {
            format!(
                "{} / {}",
                format_bytes(pod.mem_used_bytes),
                format_bytes(pod.mem_limit_bytes)
            )
        } else {
            format_bytes(pod.mem_used_bytes)
        };
        let vols = if pod.volumes.is_empty() {
            "-".to_owned()
        } else {
            pod.volumes.join(", ")
        };

        table_rows.push(
            div()
                .id(SharedString::from(format!("pod-row-{}", pod.pod_id)))
                .flex()
                .items_center()
                .gap_2()
                .w_full()
                .px_3()
                .py_1p5()
                .border_b_1()
                .border_color(if pod_selected {
                    theme::accent()
                } else {
                    theme::border()
                })
                .bg(if pod_selected {
                    theme::bg_elevated()
                } else {
                    theme::bg_surface()
                })
                .hover(|s| s.border_color(theme::accent()))
                .cursor_pointer()
                .on_click(cx.listener({
                    let pod_id = pod_id.clone();
                    move |this, _ev, _win, cx| {
                        this.select_resource(SelectedItem::Pod(pod_id.clone()), &pod_engine, cx);
                    }
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .flex_1()
                        .min_w(px(160.0))
                        .overflow_hidden()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::pod())
                        .child(
                            div()
                                .id(SharedString::from(format!("pod-tog-{}", pod.pod_id)))
                                .flex_shrink_0()
                                .px_1()
                                .rounded_sm()
                                .bg(theme::bg_base())
                                .on_click(cx.listener({
                                    let pod_id = pod_id.clone();
                                    move |this, _ev, _win, cx| {
                                        if !this.state.collapsed_pods.remove(&pod_id) {
                                            this.state.collapsed_pods.insert(pod_id.clone());
                                        }
                                        cx.notify();
                                        cx.stop_propagation();
                                    }
                                }))
                                .child(marker),
                        )
                        .child(format!("[POD] {}", pod.pod_name)),
                )
                .child(
                    div()
                        .w(px(80.0))
                        .text_xs()
                        .text_color(theme::status_color(&pod.status))
                        .child(pod.status.clone()),
                )
                .child(
                    div()
                        .w(px(68.0))
                        .text_xs()
                        .text_color(theme::usage_color(pod.cpu_percent))
                        .child(format!("{:.1}%", pod.cpu_percent)),
                )
                .child(
                    div()
                        .w(px(132.0))
                        .text_xs()
                        .text_color(theme::text())
                        .child(mem_str),
                )
                .child(
                    div()
                        .w(px(120.0))
                        .text_xs()
                        .text_color(theme::muted())
                        .child(format!(
                            "{} / {}",
                            format_bytes(pod.net_rx_bytes),
                            format_bytes(pod.net_tx_bytes)
                        )),
                )
                .child(
                    div()
                        .w(px(120.0))
                        .text_xs()
                        .text_color(theme::muted())
                        .child(format!(
                            "{} / {}",
                            format_bytes(pod.block_read_bytes),
                            format_bytes(pod.block_write_bytes)
                        )),
                )
                .child(
                    div()
                        .w(px(48.0))
                        .text_xs()
                        .text_color(theme::text())
                        .child(format!("{}", pod.pids)),
                )
                .child(
                    div()
                        .w(px(110.0))
                        .overflow_hidden()
                        .text_xs()
                        .text_color(theme::muted())
                        .child(vols),
                ),
        );

        if !collapsed {
            let mut members: Vec<_> = pod.containers.iter().collect();
            st.sort_containers(&mut members);
            for c in members {
                let c_sel = st.selected.as_ref() == Some(&SelectedItem::Container(c.id.clone()));
                table_rows.push(container_stats_row(format!("  └ {}", c.name), c, c_sel, cx));
            }
        }
    }

    let mut ungrouped: Vec<_> = st
        .stats_snapshot
        .ungrouped_containers
        .iter()
        .filter(|c| fuzzy_match(&st.search_query, &c.name))
        .collect();
    st.sort_containers(&mut ungrouped);
    for c in ungrouped {
        let c_sel = st.selected.as_ref() == Some(&SelectedItem::Container(c.id.clone()));
        table_rows.push(container_stats_row(
            format!("• {} ({})", c.name, c.engine),
            c,
            c_sel,
            cx,
        ));
    }

    div()
        .flex()
        .flex_col()
        .gap_3()
        .size_full()
        .p_4()
        .child(host_row)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .rounded_lg()
                .border_1()
                .border_color(theme::border())
                .bg(theme::bg_surface())
                .overflow_hidden()
                .child(header_row)
                .child(
                    div()
                        .id("dashboard-table-scroll")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .overflow_y_scroll()
                        .children(table_rows),
                ),
        )
}
