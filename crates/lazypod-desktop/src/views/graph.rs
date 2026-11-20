// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Interactive, filtered, movable and zoomable dependency graph canvas.

use std::collections::{HashMap, HashSet};

use gpui::{canvas, div, point, prelude::*, px, Context, PathBuilder, SharedString};

use super::graph_toolbar::render_graph_toolbar;
use crate::app::LazypodDesktop;
use crate::graph_model::{GraphEdge, GraphNode, NodeKind};
use crate::state::{fuzzy_match, DragTarget, SelectedItem};
use crate::theme;

#[allow(clippy::too_many_lines)]
pub fn render_graph(app: &LazypodDesktop, cx: &mut Context<LazypodDesktop>) -> impl IntoElement {
    let st = &app.state;
    let f = &st.graph.filters;
    let zoom = st.graph.zoom.clamp(0.45, 2.0);
    let pan = st.graph.pan;

    let mut candidate_nodes: Vec<GraphNode> = st
        .graph
        .nodes
        .iter()
        .filter(|n| {
            let kind_ok = match n.kind {
                NodeKind::Pod => f.show_pods,
                NodeKind::Container => f.show_containers,
                NodeKind::Image => f.show_images,
                NodeKind::Volume => f.show_volumes,
                NodeKind::Network => f.show_networks,
            };
            let run_ok = !f.running_only || n.is_running;
            let infra_ok = !f.hide_infra || !n.is_infra;
            let search_ok = fuzzy_match(&st.search_query, &n.label)
                || fuzzy_match(&st.search_query, &n.subtitle);
            kind_ok && run_ok && infra_ok && search_ok
        })
        .cloned()
        .collect();

    let candidate_ids: HashSet<String> = candidate_nodes.iter().map(|n| n.id.clone()).collect();
    let visible_edges: Vec<&GraphEdge> = st
        .graph
        .edges
        .iter()
        .filter(|e| candidate_ids.contains(&e.from) && candidate_ids.contains(&e.to))
        .collect();

    if f.connected_only {
        let mut connected = HashSet::new();
        for e in &visible_edges {
            connected.insert(e.from.clone());
            connected.insert(e.to.clone());
        }
        candidate_nodes.retain(|n| connected.contains(&n.id));
    }

    let node_w = 228.0 * zoom;
    let node_h = 60.0 * zoom;

    let mut pos_map = HashMap::new();
    let mut selected_graph_id: Option<String> = None;
    for n in &candidate_nodes {
        let sx = pan.0 + n.x * zoom;
        let sy = pan.1 + n.y * zoom;
        pos_map.insert(n.id.clone(), (sx, sy));
        if is_node_selected(st.selected.as_ref(), n) {
            selected_graph_id = Some(n.id.clone());
        }
    }

    let edges_for_paint: Vec<(f32, f32, f32, f32, gpui::Rgba, f32)> = visible_edges
        .iter()
        .filter_map(|e| {
            let (x1, y1) = pos_map.get(&e.from)?;
            let (x2, y2) = pos_map.get(&e.to)?;
            let highlighted = selected_graph_id
                .as_ref()
                .is_some_and(|sid| sid == &e.from || sid == &e.to);
            let dimmed = selected_graph_id.is_some() && !highlighted;
            let mut color = kind_color(e.kind);
            if dimmed {
                color.a = 0.16;
            } else if highlighted {
                color.a = 1.0;
            } else {
                color.a = 0.65;
            }
            let stroke = if highlighted { 2.5 } else { 1.5 };
            Some((
                x1 + node_w,
                y1 + node_h * 0.5,
                *x2,
                y2 + node_h * 0.5,
                color,
                stroke,
            ))
        })
        .collect();

    // Paint edges in window-space by offsetting local coordinates with `bounds.origin`.
    let edge_canvas = canvas(
        |_, _, _| {},
        move |bounds, (), window, _cx| {
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();
            let max_x = ox + f32::from(bounds.size.width);
            let max_y = oy + f32::from(bounds.size.height);

            for (x1, y1, x2, y2, color, stroke) in &edges_for_paint {
                let wx1 = ox + x1;
                let wy1 = oy + y1;
                let wx2 = ox + x2;
                let wy2 = oy + y2;
                if (wx1 < ox && wx2 < ox)
                    || (wx1 > max_x && wx2 > max_x)
                    || (wy1 < oy && wy2 < oy)
                    || (wy1 > max_y && wy2 > max_y)
                {
                    continue;
                }
                let mut builder = PathBuilder::stroke(px(*stroke));
                let dx = ((wx2 - wx1).abs() * 0.45).max(40.0);
                builder.move_to(point(px(wx1), px(wy1)));
                builder.cubic_bezier_to(
                    point(px(wx2), px(wy2)),
                    point(px(wx1 + dx), px(wy1)),
                    point(px(wx2 - dx), px(wy2)),
                );
                builder.move_to(point(px(wx2 - 7.0), px(wy2 - 4.0)));
                builder.line_to(point(px(wx2), px(wy2)));
                builder.line_to(point(px(wx2 - 7.0), px(wy2 + 4.0)));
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

    let node_elements: Vec<gpui::AnyElement> = candidate_nodes
        .into_iter()
        .map(|n| {
            let sx = pan.0 + n.x * zoom;
            let sy = pan.1 + n.y * zoom;
            let color = kind_color(n.kind);
            let is_selected = is_node_selected(st.selected.as_ref(), &n);
            let status_dot = if n.is_running {
                theme::running()
            } else {
                theme::muted()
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
                .px_3()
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
                .gap_1()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(div().text_xs().text_color(status_dot).child("●"))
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
                                .flex_1()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::text())
                                .overflow_hidden()
                                .child(n.label),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme::muted())
                        .overflow_hidden()
                        .child(n.subtitle),
                )
                .into_any_element()
        })
        .collect();

    let has_nodes = !node_elements.is_empty();

    div()
        .flex()
        .flex_col()
        .size_full()
        .child(render_graph_toolbar(app, cx))
        .child(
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
                .children(node_elements)
                .when(!has_nodes, |canvas_div| {
                    canvas_div.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_full()
                            .child(
                                div()
                                    .p_4()
                                    .rounded_lg()
                                    .bg(theme::bg_surface())
                                    .border_1()
                                    .border_color(theme::border())
                                    .text_xs()
                                    .text_color(theme::muted())
                                    .child("No resources match the current filters. Toggle 'Running Only' off or adjust filter pills above."),
                            ),
                    )
                }),
        )
}

fn is_node_selected(selected: Option<&SelectedItem>, n: &GraphNode) -> bool {
    match (selected, n.kind) {
        (Some(SelectedItem::Pod(id)), NodeKind::Pod)
        | (Some(SelectedItem::Container(id)), NodeKind::Container)
        | (Some(SelectedItem::Image(id)), NodeKind::Image)
        | (Some(SelectedItem::Volume(id)), NodeKind::Volume)
        | (Some(SelectedItem::Network(id)), NodeKind::Network) => id == &n.raw_id,
        _ => false,
    }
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
