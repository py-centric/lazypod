// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Interactive movable and zoomable dependency graph canvas for Pods, Containers, Images, Volumes, and Networks.

use gpui::{canvas, div, point, prelude::*, px, Context, PathBuilder, SharedString};

use crate::app::LazypodDesktop;
use crate::graph_model::{GraphEdge, GraphNode, NodeKind};
use crate::state::{fuzzy_match, DragTarget, SelectedItem};
use crate::theme;

#[allow(clippy::too_many_lines)]
pub fn render_graph(app: &LazypodDesktop, cx: &mut Context<LazypodDesktop>) -> impl IntoElement {
    let st = &app.state;
    let zoom = st.graph.zoom.clamp(0.45, 2.0);
    let pan = st.graph.pan;

    let visible_nodes: Vec<GraphNode> = st
        .graph
        .nodes
        .iter()
        .filter(|n| {
            fuzzy_match(&st.search_query, &n.label) || fuzzy_match(&st.search_query, &n.subtitle)
        })
        .cloned()
        .collect();

    let node_w = 188.0 * zoom;
    let node_h = 54.0 * zoom;

    let mut pos_map = std::collections::HashMap::new();
    for n in &visible_nodes {
        let sx = pan.0 + n.x * zoom;
        let sy = pan.1 + n.y * zoom;
        pos_map.insert(n.id.clone(), (sx, sy));
    }

    let edges_for_paint: Vec<(f32, f32, f32, f32, gpui::Rgba)> = st
        .graph
        .edges
        .iter()
        .filter_map(|e: &GraphEdge| {
            let (x1, y1) = pos_map.get(&e.from)?;
            let (x2, y2) = pos_map.get(&e.to)?;
            let color = kind_color(e.kind);
            Some((
                x1 + node_w,
                y1 + node_h * 0.5,
                *x2,
                y2 + node_h * 0.5,
                color,
            ))
        })
        .collect();

    let edge_canvas = canvas(
        |_, _, _| {},
        move |_bounds, (), window, _cx| {
            for (x1, y1, x2, y2, color) in &edges_for_paint {
                let mut builder = PathBuilder::stroke(px(1.75));
                let dx = ((x2 - x1).abs() * 0.45).max(36.0);
                builder.move_to(point(px(*x1), px(*y1)));
                builder.cubic_bezier_to(
                    point(px(*x2), px(*y2)),
                    point(px(x1 + dx), px(*y1)),
                    point(px(x2 - dx), px(*y2)),
                );
                // Arrowhead at target port
                builder.move_to(point(px(x2 - 7.0), px(y2 - 4.0)));
                builder.line_to(point(px(*x2), px(*y2)));
                builder.line_to(point(px(x2 - 7.0), px(y2 + 4.0)));
                if let Ok(path) = builder.build() {
                    window.paint_path(path, *color);
                }
            }
        },
    )
    .size_full()
    .absolute()
    .top_0()
    .left_0();

    let node_elements: Vec<gpui::AnyElement> = visible_nodes
        .into_iter()
        .map(|n| {
            let sx = pan.0 + n.x * zoom;
            let sy = pan.1 + n.y * zoom;
            let color = kind_color(n.kind);
            let is_selected = match (&st.selected, n.kind) {
                (Some(SelectedItem::Pod(id)), NodeKind::Pod)
                | (Some(SelectedItem::Container(id)), NodeKind::Container)
                | (Some(SelectedItem::Image(id)), NodeKind::Image)
                | (Some(SelectedItem::Volume(id)), NodeKind::Volume)
                | (Some(SelectedItem::Network(id)), NodeKind::Network) => id == &n.raw_id,
                _ => false,
            };

            let nid = n.id.clone();
            let raw_id = n.raw_id.clone();
            let engine = n.engine.clone();
            let kind = n.kind;
            let nx = n.x;
            let ny = n.y;

            div()
                .id(SharedString::from(format!("gnode-{}", n.id)))
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(node_w))
                .h(px(node_h))
                .px_2p5()
                .py_1p5()
                .rounded_lg()
                .bg(if is_selected {
                    theme::bg_elevated()
                } else {
                    theme::bg_surface()
                })
                .border_1()
                .border_color(if is_selected { theme::accent() } else { color })
                .cursor_grab()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, ev: &gpui::MouseDownEvent, _win, cx| {
                        let mx: f32 = ev.position.x.into();
                        let my: f32 = ev.position.y.into();
                        this.state.active_drag = Some(DragTarget::GraphNode {
                            id: nid.clone(),
                            start_mouse: (mx, my),
                            start_pos: (nx, ny),
                        });
                        this.select_resource(
                            match kind {
                                NodeKind::Pod => SelectedItem::Pod(raw_id.clone()),
                                NodeKind::Container => SelectedItem::Container(raw_id.clone()),
                                NodeKind::Image => SelectedItem::Image(raw_id.clone()),
                                NodeKind::Volume => SelectedItem::Volume(raw_id.clone()),
                                NodeKind::Network => SelectedItem::Network(raw_id.clone()),
                            },
                            &engine,
                            cx,
                        );
                        cx.stop_propagation();
                    }),
                )
                .flex()
                .flex_col()
                .justify_center()
                .gap_0p5()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .px_1()
                                .rounded_sm()
                                .bg(theme::bg_base())
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(color)
                                .child(n.kind.badge()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::text())
                                .child(n.label),
                        ),
                )
                .child(div().text_xs().text_color(theme::muted()).child(n.subtitle))
                .into_any_element()
        })
        .collect();

    let toolbar = div()
        .flex()
        .items_center()
        .justify_between()
        .px_4()
        .py_2()
        .bg(theme::bg_surface())
        .border_b_1()
        .border_color(theme::border())
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(graph_btn(
                    "g-zoom-out",
                    "Zoom -",
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.zoom = (this.state.graph.zoom - 0.15).max(0.45);
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::text())
                        .child(format!("{:.0}%", zoom * 100.0)),
                )
                .child(graph_btn(
                    "g-zoom-in",
                    "Zoom +",
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.zoom = (this.state.graph.zoom + 0.15).min(2.0);
                        cx.notify();
                    }),
                ))
                .child(graph_btn(
                    "g-reset",
                    "Reset Layout",
                    cx.listener(|this, _ev, _win, cx| {
                        this.state.graph.pan = (24.0, 24.0);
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
                .items_center()
                .gap_3()
                .text_xs()
                .child(div().text_color(theme::pod()).child("● Pod"))
                .child(div().text_color(theme::accent()).child("● Container"))
                .child(div().text_color(theme::docker()).child("● Image"))
                .child(div().text_color(theme::warning()).child("● Volume"))
                .child(div().text_color(theme::running()).child("● Network")),
        );

    div().flex().flex_col().size_full().child(toolbar).child(
        div()
            .id("graph-canvas-bg")
            .relative()
            .flex_1()
            .size_full()
            .overflow_hidden()
            .bg(theme::bg_base())
            .cursor_move()
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, ev: &gpui::MouseDownEvent, _win, _cx| {
                    let mx: f32 = ev.position.x.into();
                    let my: f32 = ev.position.y.into();
                    this.state.active_drag = Some(DragTarget::GraphPan {
                        start_mouse: (mx, my),
                        start_pan: this.state.graph.pan,
                    });
                }),
            )
            .child(edge_canvas)
            .children(node_elements),
    )
}

fn kind_color(kind: NodeKind) -> gpui::Rgba {
    match kind {
        NodeKind::Pod => theme::pod(),
        NodeKind::Container => theme::accent(),
        NodeKind::Image => theme::docker(),
        NodeKind::Volume => theme::warning(),
        NodeKind::Network => theme::running(),
    }
}

fn graph_btn(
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
