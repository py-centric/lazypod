// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Embedded in-app interactive container shell drawer rendered with GPUI.

use gpui::{div, prelude::*, px, rgb, Context, IntoElement, SharedString};

use crate::app::LazypodDesktop;
use crate::theme;

#[allow(clippy::too_many_lines)]
pub fn render_terminal_pane(
    app: &LazypodDesktop,
    cx: &mut Context<LazypodDesktop>,
) -> impl IntoElement {
    let st = &app.state;
    let Some(term) = &st.terminal else {
        return div().into_any_element();
    };

    let alive = term.is_alive();
    let title = term.title.clone();
    let focused = st.terminal_focused;

    let mut line_elements: Vec<gpui::AnyElement> = Vec::new();
    if let Ok(parser) = term.parser.lock() {
        let screen = parser.screen();
        let (rows, cols) = screen.size();
        let (cur_r, cur_c) = screen.cursor_position();

        for r in 0..rows {
            let mut spans: Vec<gpui::AnyElement> = Vec::new();
            let mut buf = String::new();
            let mut cur_fg = vt100::Color::Default;

            for c in 0..cols {
                let cell = screen.cell(r, c);
                let (ch, fg, is_cursor) = if let Some(cell) = cell {
                    let text = cell.contents();
                    let ch = if text.is_empty() {
                        " ".to_owned()
                    } else {
                        text
                    };
                    (ch, cell.fgcolor(), r == cur_r && c == cur_c && focused)
                } else {
                    (
                        " ".to_owned(),
                        vt100::Color::Default,
                        r == cur_r && c == cur_c && focused,
                    )
                };

                if is_cursor {
                    if !buf.is_empty() {
                        spans.push(
                            div()
                                .text_color(vt_color(cur_fg))
                                .child(std::mem::take(&mut buf))
                                .into_any_element(),
                        );
                    }
                    spans.push(
                        div()
                            .bg(theme::accent())
                            .text_color(theme::bg_base())
                            .child(ch)
                            .into_any_element(),
                    );
                    cur_fg = fg;
                    continue;
                }

                if fg != cur_fg && !buf.is_empty() {
                    spans.push(
                        div()
                            .text_color(vt_color(cur_fg))
                            .child(std::mem::take(&mut buf))
                            .into_any_element(),
                    );
                }
                cur_fg = fg;
                buf.push_str(&ch);
            }
            if !buf.is_empty() {
                let trimmed = buf.trim_end().to_owned();
                if !trimmed.is_empty() || spans.is_empty() {
                    spans.push(
                        div()
                            .text_color(vt_color(cur_fg))
                            .child(if trimmed.is_empty() {
                                " ".to_owned()
                            } else {
                                trimmed
                            })
                            .into_any_element(),
                    );
                }
            }

            line_elements.push(
                div()
                    .id(SharedString::from(format!("trow-{r}")))
                    .flex()
                    .h(px(15.0))
                    .text_xs()
                    .children(spans)
                    .into_any_element(),
            );
        }
    }

    div()
        .id("embedded-terminal-pane")
        .w_full()
        .h(px(st.terminal_height))
        .flex()
        .flex_col()
        .bg(theme::bg_base())
        .border_t_1()
        .border_color(if focused {
            theme::accent()
        } else {
            theme::border()
        })
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this, _ev, _win, cx| {
                this.state.terminal_focused = true;
                cx.notify();
                cx.stop_propagation();
            }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_3()
                .py_1()
                .bg(theme::bg_surface())
                .border_b_1()
                .border_color(theme::border())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::accent())
                                .child(format!("SHELL  |  {title}")),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if alive {
                                    theme::running()
                                } else {
                                    theme::stopped()
                                })
                                .child(if alive {
                                    if focused {
                                        "[ACTIVE - click outside for search]"
                                    } else {
                                        "[CLICK TO TYPE]"
                                    }
                                } else {
                                    "[EXITED]"
                                }),
                        ),
                )
                .child(
                    div()
                        .id("terminal-close-btn")
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(theme::bg_elevated())
                        .text_xs()
                        .text_color(theme::muted())
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _ev, _win, cx| {
                            this.state.terminal = None;
                            this.state.terminal_focused = false;
                            cx.notify();
                        }))
                        .child("Close ✕"),
                ),
        )
        .child(
            div()
                .id("terminal-grid-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .p_2()
                .font_family("monospace")
                .overflow_y_scroll()
                .children(line_elements),
        )
        .into_any_element()
}

#[allow(clippy::unreadable_literal)]
fn vt_color(c: vt100::Color) -> gpui::Rgba {
    match c {
        vt100::Color::Default => theme::text(),
        vt100::Color::Rgb(r, g, b) => {
            rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
        }
        vt100::Color::Idx(idx) => match idx {
            0 => rgb(0x0B0F19),
            1 | 9 => theme::stopped(),
            2 | 10 => theme::running(),
            3 | 11 => theme::warning(),
            4 | 12 => theme::docker(),
            5 | 13 => theme::pod(),
            6 | 14 => theme::accent(),
            7 | 15 => theme::text(),
            _ => theme::muted(),
        },
    }
}
