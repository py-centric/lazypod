// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Toolbar with zoom controls and node/status filters for the Dependency Graph.

use gpui::{div, prelude::*, Context, SharedString};

use crate::app::LazypodDesktop;
use crate::theme;

#[allow(clippy::too_many_lines)]
pub(super) fn render_graph_toolbar(
    app: &LazypodDesktop,
    cx: &mut Context<LazypodDesktop>,
) -> gpui::Div {
    let f = &app.state.graph.filters;
    let zoom = app.state.graph.zoom.clamp(0.45, 2.0);

    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .px_4()
        .py_2()
        .bg(theme::bg_surface())
        .border_b_1()
        .border_color(theme::border())
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(toolbar_btn(
                    "g-zoom-out",
                    "Zoom -",
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.zoom = (this.state.graph.zoom - 0.15).max(0.45);
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .px_1()
                        .text_xs()
                        .text_color(theme::text())
                        .child(format!("{:.0}%", zoom * 100.0)),
                )
                .child(toolbar_btn(
                    "g-zoom-in",
                    "Zoom +",
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.zoom = (this.state.graph.zoom + 0.15).min(2.0);
                        cx.notify();
                    }),
                ))
                .child(toolbar_btn(
                    "g-reset",
                    "Reset Layout",
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.pan = (32.0, 24.0);
                        this.state.graph.zoom = 1.0;
                        this.state.graph.rebuild(
                            &this.state.pods,
                            &this.state.running,
                            &this.state.stopped,
                            &this.state.images,
                            &this.state.volumes,
                            &this.state.networks,
                            false,
                        );
                        cx.notify();
                    }),
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1p5()
                .child(filter_pill(
                    "gf-running",
                    "Running Only",
                    f.running_only,
                    theme::running(),
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.filters.running_only =
                            !this.state.graph.filters.running_only;
                        cx.notify();
                    }),
                ))
                .child(filter_pill(
                    "gf-infra",
                    "Hide Infra",
                    f.hide_infra,
                    theme::accent(),
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.filters.hide_infra = !this.state.graph.filters.hide_infra;
                        cx.notify();
                    }),
                ))
                .child(filter_pill(
                    "gf-connected",
                    "Connected",
                    f.connected_only,
                    theme::accent(),
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.filters.connected_only =
                            !this.state.graph.filters.connected_only;
                        cx.notify();
                    }),
                ))
                .child(div().w(gpui::px(8.0)))
                .child(filter_pill(
                    "gf-pods",
                    "Pods",
                    f.show_pods,
                    theme::pod(),
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.filters.show_pods = !this.state.graph.filters.show_pods;
                        cx.notify();
                    }),
                ))
                .child(filter_pill(
                    "gf-ctrs",
                    "Containers",
                    f.show_containers,
                    theme::accent(),
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.filters.show_containers =
                            !this.state.graph.filters.show_containers;
                        cx.notify();
                    }),
                ))
                .child(filter_pill(
                    "gf-nets",
                    "Networks",
                    f.show_networks,
                    theme::running(),
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.filters.show_networks =
                            !this.state.graph.filters.show_networks;
                        cx.notify();
                    }),
                ))
                .child(filter_pill(
                    "gf-vols",
                    "Volumes",
                    f.show_volumes,
                    theme::warning(),
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.filters.show_volumes =
                            !this.state.graph.filters.show_volumes;
                        cx.notify();
                    }),
                ))
                .child(filter_pill(
                    "gf-imgs",
                    "Images",
                    f.show_images,
                    theme::docker(),
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.filters.show_images =
                            !this.state.graph.filters.show_images;
                        cx.notify();
                    }),
                )),
        )
}

fn toolbar_btn(
    id: &'static str,
    label: &'static str,
    handler: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .px_2p5()
        .py_1()
        .rounded_md()
        .bg(theme::bg_elevated())
        .border_1()
        .border_color(theme::border())
        .text_xs()
        .text_color(theme::text())
        .cursor_pointer()
        .on_click(handler)
        .child(label)
}

fn filter_pill(
    id: &'static str,
    label: &'static str,
    active: bool,
    color: gpui::Rgba,
    handler: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(if active {
            theme::bg_elevated()
        } else {
            theme::bg_base()
        })
        .border_1()
        .border_color(if active { color } else { theme::border() })
        .text_xs()
        .text_color(if active {
            theme::text()
        } else {
            theme::muted()
        })
        .cursor_pointer()
        .on_click(handler)
        .child(
            div()
                .text_xs()
                .text_color(if active { color } else { theme::muted() })
                .child(if active { "●" } else { "○" }),
        )
        .child(label)
}
