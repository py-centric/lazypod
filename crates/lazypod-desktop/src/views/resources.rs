// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Resource list views for Containers, Pods, Images, Volumes, and Networks.

use gpui::{div, prelude::*, Context, SharedString};
use lazypod_core::ResourceAction;

use super::storage_resources::{push_image_rows, push_network_rows, push_volume_rows};
use crate::app::LazypodDesktop;
use crate::state::{format_bytes, fuzzy_match, NavSection, SelectedItem};
use crate::theme;

/// Render the active resource list view (`Containers`, `Pods`, `Images`, `Volumes`, `Networks`).
#[allow(clippy::too_many_lines)]
pub fn render_resource_list(
    app: &LazypodDesktop,
    cx: &mut Context<LazypodDesktop>,
) -> impl IntoElement {
    let st = &app.state;
    let mut rows: Vec<gpui::AnyElement> = Vec::new();

    match st.section {
        NavSection::Containers => {
            for c in st.running.iter().chain(st.stopped.iter()) {
                let name = c
                    .get_names()
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| c.id[..std::cmp::min(12, c.id.len())].to_owned());
                if !fuzzy_match(&st.search_query, &name) && !fuzzy_match(&st.search_query, &c.image)
                {
                    continue;
                }
                let is_running = c.is_running();
                let mem_badge = if is_running {
                    st.find_container_stats(&c.engine, &c.id, &name)
                        .map_or_else(|| "-".to_owned(), |s| format_bytes(s.mem_used_bytes))
                } else {
                    "stopped".to_owned()
                };
                let cid = c.id.clone();
                let engine = c.engine.clone();
                let selected = st.selected.as_ref() == Some(&SelectedItem::Container(cid.clone()));

                let mut action_bar = div().flex().gap_1();
                if is_running {
                    action_bar = action_bar
                        .child(action_btn(
                            format!("stop-{cid}"),
                            "Stop",
                            theme::warning(),
                            cx.listener({
                                let engine = engine.clone();
                                let cid = cid.clone();
                                move |this, _ev, _win, cx| {
                                    this.run_action(
                                        "container",
                                        &engine,
                                        &cid,
                                        ResourceAction::Stop,
                                        cx,
                                    );
                                }
                            }),
                        ))
                        .child(action_btn(
                            format!("exec-{cid}"),
                            "Shell",
                            theme::accent(),
                            cx.listener({
                                let engine = engine.clone();
                                let cid = cid.clone();
                                move |this, _ev, _win, cx| {
                                    this.open_terminal_exec(&engine, &cid, cx);
                                }
                            }),
                        ));
                } else {
                    action_bar = action_bar.child(action_btn(
                        format!("start-{cid}"),
                        "Start",
                        theme::running(),
                        cx.listener({
                            let engine = engine.clone();
                            let cid = cid.clone();
                            move |this, _ev, _win, cx| {
                                this.run_action(
                                    "container",
                                    &engine,
                                    &cid,
                                    ResourceAction::Start,
                                    cx,
                                );
                            }
                        }),
                    ));
                }
                action_bar = action_bar.child(action_btn(
                    format!("rm-{cid}"),
                    "Remove",
                    theme::stopped(),
                    cx.listener({
                        let engine = engine.clone();
                        let cid = cid.clone();
                        move |this, _ev, _win, cx| {
                            this.run_action("container", &engine, &cid, ResourceAction::Remove, cx);
                        }
                    }),
                ));

                rows.push(
                    row_card(format!("c-row-{cid}"), selected)
                        .on_click(cx.listener({
                            let cid = cid.clone();
                            let engine = engine.clone();
                            move |this, _ev, _win, cx| {
                                this.select_resource(
                                    SelectedItem::Container(cid.clone()),
                                    &engine,
                                    cx,
                                );
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .gap_0p5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(engine_pill(&c.engine))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(theme::text())
                                                .overflow_hidden()
                                                .child(name),
                                        )
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_xs()
                                                .text_color(theme::status_color(&c.get_state_str()))
                                                .child(c.get_state_str()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme::muted())
                                        .overflow_hidden()
                                        .child(format!("{}  •  Mem: {mem_badge}", c.image)),
                                ),
                        )
                        .child(div().flex_shrink_0().child(action_bar))
                        .into_any_element(),
                );
            }
        }
        NavSection::Pods => {
            for p in &st.pods {
                if !fuzzy_match(&st.search_query, &p.name) {
                    continue;
                }
                let pid = p.id.clone();
                let engine = p.engine.clone();
                let selected = st.selected.as_ref() == Some(&SelectedItem::Pod(pid.clone()));
                rows.push(
                    row_card(format!("pod-card-{pid}"), selected)
                        .on_click(cx.listener({
                            let pid = pid.clone();
                            let engine = engine.clone();
                            move |this, _ev, _win, cx| {
                                this.select_resource(SelectedItem::Pod(pid.clone()), &engine, cx);
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(engine_pill(&p.engine))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(theme::pod())
                                                .child(p.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme::status_color(&p.status))
                                                .child(p.status.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme::muted())
                                        .child(format!("Containers: {}", p.containers.len())),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .child(action_btn(
                                    format!("pstart-{pid}"),
                                    "Start",
                                    theme::running(),
                                    cx.listener({
                                        let engine = engine.clone();
                                        let pid = pid.clone();
                                        move |this, _ev, _win, cx| {
                                            this.run_action(
                                                "pod",
                                                &engine,
                                                &pid,
                                                ResourceAction::Start,
                                                cx,
                                            );
                                        }
                                    }),
                                ))
                                .child(action_btn(
                                    format!("pstop-{pid}"),
                                    "Stop",
                                    theme::warning(),
                                    cx.listener({
                                        let engine = engine.clone();
                                        let pid = pid.clone();
                                        move |this, _ev, _win, cx| {
                                            this.run_action(
                                                "pod",
                                                &engine,
                                                &pid,
                                                ResourceAction::Stop,
                                                cx,
                                            );
                                        }
                                    }),
                                ))
                                .child(action_btn(
                                    format!("prm-{pid}"),
                                    "Remove",
                                    theme::stopped(),
                                    cx.listener({
                                        let engine = engine.clone();
                                        let pid = pid.clone();
                                        move |this, _ev, _win, cx| {
                                            this.run_action(
                                                "pod",
                                                &engine,
                                                &pid,
                                                ResourceAction::Remove,
                                                cx,
                                            );
                                        }
                                    }),
                                )),
                        )
                        .into_any_element(),
                );
            }
        }
        NavSection::Images => push_image_rows(app, cx, &mut rows),
        NavSection::Volumes => push_volume_rows(app, cx, &mut rows),
        NavSection::Networks => push_network_rows(app, cx, &mut rows),
        NavSection::Dashboard | NavSection::Graph => {}
    }

    if rows.is_empty() {
        rows.push(
            div()
                .p_6()
                .text_sm()
                .text_color(theme::muted())
                .child("No matching resources.")
                .into_any_element(),
        );
    }

    div()
        .id("resource-list-scroll")
        .flex()
        .flex_col()
        .gap_2()
        .size_full()
        .p_4()
        .overflow_y_scroll()
        .children(rows)
}

pub(super) fn row_card(id: String, selected: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .w_full()
        .px_3()
        .py_2p5()
        .rounded_lg()
        .border_1()
        .border_color(if selected {
            theme::accent()
        } else {
            theme::border()
        })
        .bg(if selected {
            theme::bg_elevated()
        } else {
            theme::bg_surface()
        })
        .hover(|s| s.border_color(theme::accent()))
        .cursor_pointer()
}

pub(super) fn engine_pill(engine: &str) -> gpui::Div {
    let (label, color) = if engine == "docker" {
        ("D", theme::docker())
    } else {
        ("P", theme::pod())
    };
    div()
        .flex_shrink_0()
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .bg(theme::bg_base())
        .text_xs()
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(color)
        .child(label)
}

pub(super) fn action_btn(
    id: String,
    label: &'static str,
    color: gpui::Rgba,
    handler: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .flex_shrink_0()
        .px_2p5()
        .py_1()
        .rounded_md()
        .bg(theme::bg_base())
        .border_1()
        .border_color(theme::border())
        .hover(|s| s.border_color(color))
        .text_xs()
        .text_color(color)
        .cursor_pointer()
        .on_click(handler)
        .child(label)
}
