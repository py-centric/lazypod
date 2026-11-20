// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Collapsible left navigation sidebar with engine selector and `PyCentric` footer.

use gpui::{div, prelude::*, px, Context, SharedString};

use crate::app::LazypodDesktop;
use crate::state::NavSection;
use crate::theme;

/// Render the left navigation sidebar.
#[allow(clippy::too_many_lines)]
pub fn render_sidebar(app: &LazypodDesktop, cx: &mut Context<LazypodDesktop>) -> impl IntoElement {
    let st = &app.state;
    let width = if st.sidebar_collapsed {
        px(58.0)
    } else {
        px(st.sidebar_width)
    };

    let mut nav_items = Vec::new();
    for section in NavSection::all() {
        let active = st.section == section;
        let count_badge = match section {
            NavSection::Dashboard => format!("{}", st.stats_snapshot.pods.len()),
            NavSection::Containers => format!("{}", st.running.len() + st.stopped.len()),
            NavSection::Pods => format!("{}", st.pods.len()),
            NavSection::Images => format!("{}", st.images.len()),
            NavSection::Volumes => format!("{}", st.volumes.len()),
            NavSection::Networks => format!("{}", st.networks.len()),
            NavSection::Graph => format!("{}", st.graph.nodes.len()),
        };

        let bg = if active {
            theme::bg_elevated()
        } else {
            theme::bg_surface()
        };
        let fg = if active {
            theme::accent()
        } else {
            theme::text()
        };
        let label_text: SharedString = if st.sidebar_collapsed {
            section.label().chars().take(2).collect::<String>().into()
        } else {
            section.label().into()
        };

        nav_items.push(
            div()
                .id(SharedString::from(format!("nav-{}", section.label())))
                .flex()
                .items_center()
                .justify_between()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(bg)
                .border_1()
                .border_color(if active {
                    theme::accent()
                } else {
                    theme::bg_surface()
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _ev, _win, cx| {
                    this.state.section = section;
                    this.state.selected = None;
                    cx.notify();
                }))
                .child(div().text_sm().text_color(fg).child(label_text))
                .when(!st.sidebar_collapsed, |row| {
                    row.child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .bg(theme::bg_base())
                            .text_xs()
                            .text_color(theme::muted())
                            .child(count_badge),
                    )
                }),
        );
    }

    let engine_label = if st.sidebar_collapsed {
        st.engine_filter.label().chars().take(1).collect::<String>()
    } else {
        format!("Engine: {}", st.engine_filter.label())
    };

    div()
        .w(width)
        .h_full()
        .flex()
        .flex_col()
        .justify_between()
        .bg(theme::bg_surface())
        .border_r_1()
        .border_color(theme::border())
        .p_2()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap_1()
                .child(
                    div()
                        .id("toggle-sidebar")
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_2p5()
                        .py_2()
                        .mb_2()
                        .rounded_md()
                        .bg(theme::bg_base())
                        .border_1()
                        .border_color(theme::border())
                        .hover(|s| s.border_color(theme::accent()))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _ev, _win, cx| {
                            this.state.sidebar_collapsed = !this.state.sidebar_collapsed;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::accent())
                                .child(if st.sidebar_collapsed {
                                    "LP"
                                } else {
                                    "Lazypod"
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::muted())
                                .child(if st.sidebar_collapsed { ">" } else { "<" }),
                        ),
                )
                .child(
                    div()
                        .id("sidebar-nav-scroll")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap_1()
                        .overflow_y_scroll()
                        .children(nav_items),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .pt_2()
                .border_t_1()
                .border_color(theme::border())
                .child(
                    div()
                        .id("cycle-engine")
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(theme::bg_elevated())
                        .border_1()
                        .border_color(theme::border())
                        .hover(|s| s.border_color(theme::pod()))
                        .text_xs()
                        .text_color(theme::pod())
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _ev, _win, cx| {
                            this.state.engine_filter = this.state.engine_filter.next();
                            this.refresh_all(cx);
                        }))
                        .child(engine_label),
                )
                .when(!st.sidebar_collapsed, |col| {
                    col.child(
                        div()
                            .px_3()
                            .py_1()
                            .text_xs()
                            .text_color(theme::muted())
                            .child("Built by PyCentric"),
                    )
                }),
        )
}
