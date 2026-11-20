// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Top command bar with live fuzzy search indicator, orphan toggle, prune, and refresh.

use gpui::{div, prelude::*, px, Context, SharedString, Window};

use crate::app::LazypodDesktop;
use crate::state::NavSection;
use crate::theme;

#[allow(clippy::too_many_lines)]
pub fn render_top_bar(app: &LazypodDesktop, cx: &mut Context<LazypodDesktop>) -> gpui::Div {
    let st = &app.state;
    let can_prune = matches!(
        st.section,
        NavSection::Images | NavSection::Volumes | NavSection::Networks
    );

    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .w_full()
        .px_4()
        .py_2()
        .bg(theme::bg_surface())
        .border_b_1()
        .border_color(theme::border())
        .child(
            div()
                .flex()
                .items_center()
                .flex_1()
                .min_w(px(260.0))
                .gap_3()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_base()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::text())
                        .child(st.section.label()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_1()
                        .max_w(px(340.0))
                        .min_w(px(180.0))
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .bg(theme::bg_base())
                        .border_1()
                        .border_color(if st.search_query.is_empty() {
                            theme::border()
                        } else {
                            theme::accent()
                        })
                        .text_xs()
                        .text_color(if st.search_query.is_empty() {
                            theme::muted()
                        } else {
                            theme::text()
                        })
                        .child(if st.search_query.is_empty() {
                            "Type to fuzzy search... (Esc clears)".to_owned()
                        } else {
                            format!("Fuzzy: {}", st.search_query)
                        })
                        .when(!st.search_query.is_empty(), |box_div| {
                            box_div.child(
                                div()
                                    .id("clear-search-btn")
                                    .ml_2()
                                    .px_1()
                                    .rounded_sm()
                                    .text_color(theme::muted())
                                    .hover(|s| s.text_color(theme::text()))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _ev, _win, cx| {
                                        this.state.search_query.clear();
                                        cx.notify();
                                    }))
                                    .child("✕"),
                            )
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(can_prune, |row| {
                    row.child(top_btn(
                        "toggle-orphans",
                        if st.filter_orphaned {
                            "Orphaned: ON"
                        } else {
                            "Orphaned: ALL"
                        },
                        if st.filter_orphaned {
                            theme::warning()
                        } else {
                            theme::muted()
                        },
                        cx.listener(|this, _ev, _win, cx| {
                            this.state.filter_orphaned = !this.state.filter_orphaned;
                            cx.notify();
                        }),
                    ))
                    .child(top_btn(
                        "prune-btn",
                        "Prune Orphaned",
                        theme::stopped(),
                        cx.listener(|this, _ev, _win, cx| {
                            this.prune_section(cx);
                        }),
                    ))
                })
                .child(top_btn(
                    "refresh-btn",
                    if st.is_busy {
                        "Refreshing..."
                    } else {
                        "Refresh"
                    },
                    theme::accent(),
                    cx.listener(|this, _ev, _win, cx| {
                        this.refresh_all(cx);
                    }),
                )),
        )
}

fn top_btn(
    id: &'static str,
    label: &'static str,
    color: gpui::Rgba,
    handler: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .px_3()
        .py_1()
        .rounded_md()
        .bg(theme::bg_elevated())
        .border_1()
        .border_color(theme::border())
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .on_click(handler)
        .child(label)
}
