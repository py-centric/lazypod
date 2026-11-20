// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Reusable card, sortable header, and container stats row widgets for the Dashboard.

use gpui::{div, prelude::*, px, Context, SharedString};

use crate::app::LazypodDesktop;
use crate::state::{format_bytes, SelectedItem, SortCol};
use crate::theme;

pub(super) fn metric_card(
    title: String,
    primary: String,
    secondary: String,
    pct: f64,
    bar_color: gpui::Rgba,
) -> gpui::Div {
    #[allow(clippy::cast_possible_truncation)]
    let clamped = (pct / 100.0).clamp(0.0, 1.0) as f32;
    div()
        .flex()
        .flex_col()
        .flex_1()
        .gap_1()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(theme::border())
        .bg(theme::bg_surface())
        .child(div().text_xs().text_color(theme::muted()).child(title))
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::text())
                .child(primary),
        )
        .child(
            div()
                .w_full()
                .h(px(6.0))
                .rounded_sm()
                .bg(theme::bg_base())
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(clamped))
                        .rounded_sm()
                        .bg(bar_color),
                ),
        )
        .child(div().text_xs().text_color(theme::muted()).child(secondary))
}

pub(super) fn sort_header(
    label: &'static str,
    col: SortCol,
    width: gpui::Pixels,
    app: &LazypodDesktop,
    cx: &mut Context<LazypodDesktop>,
) -> impl IntoElement {
    let is_active = app.state.sort_col == col;
    let text = if is_active {
        let arrow = if app.state.sort_desc { "▼" } else { "▲" };
        format!("{label} {arrow}")
    } else {
        label.to_owned()
    };
    div()
        .id(SharedString::from(format!("sort-col-{label}")))
        .w(width)
        .cursor_pointer()
        .text_color(if is_active {
            theme::accent()
        } else {
            theme::warning()
        })
        .on_click(cx.listener(move |this, _ev, _win, cx| {
            this.state.set_or_toggle_sort(col);
            cx.notify();
        }))
        .child(text)
}

#[allow(clippy::too_many_lines)]
pub(super) fn container_stats_row(
    label: String,
    c: &lazypod_core::models::ContainerStats,
    selected: bool,
    cx: &mut Context<LazypodDesktop>,
) -> gpui::Stateful<gpui::Div> {
    let mem_str = if c.mem_limit_bytes > 0 {
        format!(
            "{} / {}",
            format_bytes(c.mem_used_bytes),
            format_bytes(c.mem_limit_bytes)
        )
    } else {
        format_bytes(c.mem_used_bytes)
    };
    let vols = if c.volumes.is_empty() {
        "-".to_owned()
    } else {
        c.volumes.join(", ")
    };
    let cid = c.id.clone();
    let engine = c.engine.clone();

    div()
        .id(SharedString::from(format!("cstat-{}-{}", c.engine, c.id)))
        .flex()
        .items_center()
        .gap_2()
        .w_full()
        .px_3()
        .py_1()
        .border_b_1()
        .border_color(if selected {
            theme::accent()
        } else {
            theme::bg_base()
        })
        .bg(if selected {
            theme::bg_elevated()
        } else {
            theme::bg_surface()
        })
        .hover(|s| s.border_color(theme::accent()))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _ev, _win, cx| {
            this.select_resource(SelectedItem::Container(cid.clone()), &engine, cx);
        }))
        .child(
            div()
                .flex_1()
                .min_w(px(160.0))
                .overflow_hidden()
                .text_xs()
                .text_color(theme::text())
                .child(label),
        )
        .child(
            div()
                .w(px(80.0))
                .text_xs()
                .text_color(theme::status_color(&c.status))
                .child(c.status.clone()),
        )
        .child(
            div()
                .w(px(68.0))
                .text_xs()
                .text_color(theme::usage_color(c.cpu_percent))
                .child(format!("{:.1}%", c.cpu_percent)),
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
                    format_bytes(c.net_rx_bytes),
                    format_bytes(c.net_tx_bytes)
                )),
        )
        .child(
            div()
                .w(px(120.0))
                .text_xs()
                .text_color(theme::muted())
                .child(format!(
                    "{} / {}",
                    format_bytes(c.block_read_bytes),
                    format_bytes(c.block_write_bytes)
                )),
        )
        .child(
            div()
                .w(px(48.0))
                .text_xs()
                .text_color(theme::text())
                .child(format!("{}", c.pids)),
        )
        .child(
            div()
                .w(px(110.0))
                .overflow_hidden()
                .text_xs()
                .text_color(theme::muted())
                .child(vols),
        )
}
