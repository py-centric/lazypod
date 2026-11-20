// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Structured configuration extraction from Podman/Docker inspect JSON.

use gpui::{div, prelude::*, IntoElement};

use crate::theme;

pub(super) fn kv(k: &str, v: String) -> gpui::AnyElement {
    div()
        .flex()
        .gap_2()
        .text_xs()
        .child(
            div()
                .min_w(gpui::px(88.0))
                .flex_shrink_0()
                .text_color(theme::muted())
                .child(format!("{k}:")),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_color(theme::text())
                .child(v),
        )
        .into_any_element()
}

pub(super) fn section_hdr(title: &'static str) -> gpui::AnyElement {
    div()
        .mt_2()
        .text_xs()
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(theme::accent())
        .child(title)
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
pub(super) fn push_inspect_config_rows(
    json: Option<&serde_json::Value>,
    raw: Option<&String>,
    rows: &mut Vec<gpui::AnyElement>,
) {
    if let Some(v) = json {
        if let Some(cfg) = v.get("Config") {
            let cmd = cfg
                .get("Cmd")
                .and_then(|c| c.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .filter(|s| !s.is_empty());
            let ep = cfg
                .get("Entrypoint")
                .and_then(|c| c.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .filter(|s| !s.is_empty());
            if cmd.is_some() || ep.is_some() {
                rows.push(section_hdr("Configuration"));
                if let Some(e) = ep {
                    rows.push(kv("Entrypoint", e));
                }
                if let Some(c) = cmd {
                    rows.push(kv("Cmd", c));
                }
            }
            if let Some(envs) = cfg.get("Env").and_then(|e| e.as_array()) {
                if !envs.is_empty() {
                    rows.push(section_hdr("Environment"));
                    for env in envs.iter().filter_map(|x| x.as_str()).take(20) {
                        rows.push(
                            div()
                                .text_xs()
                                .text_color(theme::muted())
                                .child(mask_env(env))
                                .into_any_element(),
                        );
                    }
                }
            }
            if let Some(labels) = cfg.get("Labels").and_then(|l| l.as_object()) {
                push_labels(labels, rows);
            }
        }

        if let Some(labels) = v.get("Labels").and_then(|l| l.as_object()) {
            push_labels(labels, rows);
        }

        if let Some(mounts) = v.get("Mounts").and_then(|m| m.as_array()) {
            if !mounts.is_empty() {
                rows.push(section_hdr("Mounts"));
                for m in mounts.iter().take(12) {
                    let src = m
                        .get("Source")
                        .or_else(|| m.get("Name"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("-");
                    let dst = m.get("Destination").and_then(|x| x.as_str()).unwrap_or("-");
                    let rw = if m.get("RW").and_then(serde_json::Value::as_bool) == Some(false) {
                        "ro"
                    } else {
                        "rw"
                    };
                    rows.push(
                        div()
                            .text_xs()
                            .text_color(theme::text())
                            .child(format!("{src} -> {dst} ({rw})"))
                            .into_any_element(),
                    );
                }
            }
        }

        if let Some(subnets) = v.get("subnets").and_then(|s| s.as_array()) {
            rows.push(section_hdr("Subnets"));
            for s in subnets {
                let sub = s.get("subnet").and_then(|x| x.as_str()).unwrap_or("-");
                let gw = s.get("gateway").and_then(|x| x.as_str()).unwrap_or("-");
                rows.push(kv("Subnet", format!("{sub} (gw: {gw})")));
            }
        }

        if let Some(opts) = v.get("Options").and_then(|o| o.as_object()) {
            if !opts.is_empty() {
                rows.push(section_hdr("Options"));
                for (k, val) in opts.iter().take(12) {
                    rows.push(kv(k, val.to_string()));
                }
            }
        }
    }

    if let Some(raw_text) = raw {
        rows.push(section_hdr("Raw Inspect"));
        let preview: String = raw_text.lines().take(28).collect::<Vec<_>>().join("\n");
        rows.push(
            div()
                .p_2()
                .rounded_md()
                .bg(theme::bg_base())
                .border_1()
                .border_color(theme::border())
                .text_xs()
                .text_color(theme::muted())
                .child(preview)
                .into_any_element(),
        );
    }
}

fn push_labels(
    labels: &serde_json::Map<String, serde_json::Value>,
    rows: &mut Vec<gpui::AnyElement>,
) {
    if labels.is_empty() {
        return;
    }
    rows.push(section_hdr("Labels"));
    for (k, v) in labels.iter().take(12) {
        rows.push(kv(
            k,
            v.as_str().map_or_else(|| v.to_string(), str::to_owned),
        ));
    }
}

fn mask_env(entry: &str) -> String {
    let Some((k, _)) = entry.split_once('=') else {
        return entry.to_owned();
    };
    let upper = k.to_ascii_uppercase();
    if [
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "API_KEY",
        "PRIVATE_KEY",
    ]
    .iter()
    .any(|pat| upper.contains(pat))
    {
        format!("{k}=********")
    } else {
        entry.to_owned()
    }
}
