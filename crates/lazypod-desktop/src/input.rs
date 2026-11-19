// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Keyboard fuzzy search and mouse drag/resize handlers for Lazypod Desktop.

use gpui::{Context, KeyDownEvent, MouseMoveEvent};

use crate::app::LazypodDesktop;
use crate::state::DragTarget;
use crate::terminal::key_event_to_bytes;

pub fn handle_key_down(
    app: &mut LazypodDesktop,
    event: &KeyDownEvent,
    cx: &mut Context<LazypodDesktop>,
) {
    if app.state.terminal_focused {
        if let Some(term) = &app.state.terminal {
            if let Some(bytes) = key_event_to_bytes(event) {
                term.write_bytes(&bytes);
                cx.notify();
            }
            return;
        }
    }

    let key = event.keystroke.key.as_str();
    match key {
        "backspace" => {
            app.state.search_query.pop();
            cx.notify();
        }
        "escape" => {
            app.state.search_query.clear();
            cx.notify();
        }
        _ => {
            if let Some(ch) = &event.keystroke.key_char {
                if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                    app.state.search_query.push_str(ch);
                    cx.notify();
                }
            }
        }
    }
}

pub fn handle_mouse_move(
    app: &mut LazypodDesktop,
    ev: &MouseMoveEvent,
    cx: &mut Context<LazypodDesktop>,
) {
    let Some(drag) = app.state.active_drag.clone() else {
        return;
    };
    let mx: f32 = ev.position.x.into();
    let my: f32 = ev.position.y.into();
    match drag {
        DragTarget::SidebarResize { start_x, start_w } => {
            app.state.sidebar_width = (start_w + (mx - start_x)).clamp(150.0, 380.0);
            cx.notify();
        }
        DragTarget::InspectorResize { start_x, start_w } => {
            app.state.inspector_width = (start_w - (mx - start_x)).clamp(260.0, 760.0);
            cx.notify();
        }
        DragTarget::TerminalResize { start_y, start_h } => {
            let new_h = (start_h - (my - start_y)).clamp(150.0, 560.0);
            app.state.terminal_height = new_h;
            if let Some(term) = &mut app.state.terminal {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let rows = ((new_h - 44.0) / 15.0).max(6.0) as u16;
                let cols = term.cols;
                term.resize(cols, rows);
            }
            cx.notify();
        }
        DragTarget::GraphNode {
            id,
            start_mouse,
            start_pos,
        } => {
            let zoom = app.state.graph.zoom.max(0.45);
            let dx = (mx - start_mouse.0) / zoom;
            let dy = (my - start_mouse.1) / zoom;
            if let Some(node) = app.state.graph.nodes.iter_mut().find(|n| n.id == id) {
                node.x = start_pos.0 + dx;
                node.y = start_pos.1 + dy;
                cx.notify();
            }
        }
        DragTarget::GraphPan {
            start_mouse,
            start_pan,
        } => {
            app.state.graph.pan = (
                start_pan.0 + (mx - start_mouse.0),
                start_pan.1 + (my - start_mouse.1),
            );
            cx.notify();
        }
    }
}
