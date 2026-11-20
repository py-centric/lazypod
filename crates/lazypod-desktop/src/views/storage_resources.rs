// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Resource list rows for Images, Volumes, and Networks.

use gpui::{div, prelude::*, Context};
use lazypod_core::ResourceAction;

use super::resources::{action_btn, engine_pill, row_card};
use crate::app::LazypodDesktop;
use crate::state::{format_bytes, fuzzy_match, SelectedItem};
use crate::theme;

pub fn push_image_rows(
    app: &LazypodDesktop,
    cx: &mut Context<LazypodDesktop>,
    rows: &mut Vec<gpui::AnyElement>,
) {
    let st = &app.state;
    for img in &st.images {
        if st.filter_orphaned && !img.is_dangling() {
            continue;
        }
        let name = img
            .get_names()
            .into_iter()
            .next()
            .unwrap_or_else(|| img.id[..std::cmp::min(12, img.id.len())].to_owned());
        if !fuzzy_match(&st.search_query, &name) {
            continue;
        }
        let iid = img.id.clone();
        let engine = img.engine.clone();
        let selected = st.selected.as_ref() == Some(&SelectedItem::Image(iid.clone()));
        rows.push(
            row_card(format!("img-card-{iid}"), selected)
                .on_click(cx.listener({
                    let iid = iid.clone();
                    let engine = engine.clone();
                    move |this, _ev, _win, cx| {
                        this.select_resource(SelectedItem::Image(iid.clone()), &engine, cx);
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
                                .child(engine_pill(&img.engine))
                                .child(div().text_sm().text_color(theme::text()).child(name))
                                .when(img.is_dangling(), |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::warning())
                                            .child("[dangling]"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::muted())
                                .child(format!("Size: {}", img.get_size_str())),
                        ),
                )
                .child(action_btn(
                    format!("irm-{iid}"),
                    "Remove",
                    theme::stopped(),
                    cx.listener(move |this, _ev, _win, cx| {
                        this.run_action("image", &engine, &iid, ResourceAction::Remove, cx);
                    }),
                ))
                .into_any_element(),
        );
    }
}

pub fn push_volume_rows(
    app: &LazypodDesktop,
    cx: &mut Context<LazypodDesktop>,
    rows: &mut Vec<gpui::AnyElement>,
) {
    let st = &app.state;
    for v in &st.volumes {
        let orphan = st.is_volume_orphaned(v);
        if st.filter_orphaned && !orphan {
            continue;
        }
        if !fuzzy_match(&st.search_query, &v.name) {
            continue;
        }
        let vname = v.name.clone();
        let engine = v.engine.clone();
        let selected = st.selected.as_ref() == Some(&SelectedItem::Volume(vname.clone()));
        let size_str = st
            .volume_sizes
            .get(&v.name)
            .map_or_else(|| "Measuring...".to_owned(), |&b| format_bytes(b));
        let users = st.volume_users(&v.name);
        rows.push(
            row_card(format!("vol-card-{vname}"), selected)
                .on_click(cx.listener({
                    let vname = vname.clone();
                    let engine = engine.clone();
                    move |this, _ev, _win, cx| {
                        this.select_resource(SelectedItem::Volume(vname.clone()), &engine, cx);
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
                                .child(engine_pill(&v.engine))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(theme::text())
                                        .child(v.name.clone()),
                                )
                                .when(orphan, |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::warning())
                                            .child("[orphaned]"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::muted())
                                .child(format!("Size: {size_str}  •  Used by: {}", users.len())),
                        ),
                )
                .child(action_btn(
                    format!("vrm-{vname}"),
                    "Remove",
                    theme::stopped(),
                    cx.listener(move |this, _ev, _win, cx| {
                        this.run_action("volume", &engine, &vname, ResourceAction::Remove, cx);
                    }),
                ))
                .into_any_element(),
        );
    }
}

pub fn push_network_rows(
    app: &LazypodDesktop,
    cx: &mut Context<LazypodDesktop>,
    rows: &mut Vec<gpui::AnyElement>,
) {
    let st = &app.state;
    for n in &st.networks {
        let orphan = st.is_network_orphaned(n);
        if st.filter_orphaned && !orphan {
            continue;
        }
        if !fuzzy_match(&st.search_query, &n.name) {
            continue;
        }
        let nid = n.id.clone();
        let engine = n.engine.clone();
        let selected = st.selected.as_ref() == Some(&SelectedItem::Network(nid.clone()));
        let users = st.network_users(&n.name);
        rows.push(
            row_card(format!("net-card-{nid}"), selected)
                .on_click(cx.listener({
                    let nid = nid.clone();
                    let engine = engine.clone();
                    move |this, _ev, _win, cx| {
                        this.select_resource(SelectedItem::Network(nid.clone()), &engine, cx);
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
                                .child(engine_pill(&n.engine))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(theme::text())
                                        .child(n.name.clone()),
                                )
                                .when(orphan, |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::warning())
                                            .child("[orphaned]"),
                                    )
                                }),
                        )
                        .child(div().text_xs().text_color(theme::muted()).child(format!(
                            "Driver: {}  •  Used by: {}",
                            n.driver,
                            users.len()
                        ))),
                )
                .child(action_btn(
                    format!("nrm-{nid}"),
                    "Remove",
                    theme::stopped(),
                    cx.listener(move |this, _ev, _win, cx| {
                        this.run_action("network", &engine, &nid, ResourceAction::Remove, cx);
                    }),
                ))
                .into_any_element(),
        );
    }
}
