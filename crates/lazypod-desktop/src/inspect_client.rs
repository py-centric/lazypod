// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Async CLI inspect, volume size measurement, and terminal shell helpers.

use std::collections::HashMap;

use crate::state::SelectedItem;

pub async fn fetch_inspect_json(
    engine: String,
    item: SelectedItem,
) -> (Option<serde_json::Value>, Option<String>) {
    let args: Vec<&str> = match &item {
        SelectedItem::Container(id) => vec!["inspect", id.as_str()],
        SelectedItem::Pod(id) => vec!["pod", "inspect", id.as_str()],
        SelectedItem::Image(id) => vec!["image", "inspect", id.as_str()],
        SelectedItem::Volume(name) => vec!["volume", "inspect", name.as_str()],
        SelectedItem::Network(id) => vec!["network", "inspect", id.as_str()],
    };

    let mut cmd = tokio::process::Command::new(&engine);
    cmd.args(&args);
    let Ok(Ok(out)) =
        tokio::time::timeout(std::time::Duration::from_millis(2500), cmd.output()).await
    else {
        return (None, Some("Inspect timed out".to_owned()));
    };

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        return (
            None,
            Some(if err.is_empty() {
                "Inspect failed".to_owned()
            } else {
                err
            }),
        );
    }

    let raw = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    let parsed = serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .map(|v| match v {
            serde_json::Value::Array(mut arr) if !arr.is_empty() => arr.remove(0),
            other => other,
        });
    let pretty = parsed
        .as_ref()
        .and_then(|v| serde_json::to_string_pretty(v).ok())
        .or(Some(raw));
    (parsed, pretty)
}

pub async fn measure_volume_sizes(targets: Vec<(String, String)>) -> HashMap<String, u64> {
    let mut map = HashMap::new();
    for (name, path) in targets {
        let mut cmd = tokio::process::Command::new("du");
        cmd.args(["-sb", &path]);
        if let Ok(Ok(out)) =
            tokio::time::timeout(std::time::Duration::from_millis(1500), cmd.output()).await
        {
            if out.status.success() {
                if let Some(bytes) = String::from_utf8_lossy(&out.stdout)
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    map.insert(name, bytes);
                }
            }
        }
    }
    map
}

pub fn launch_terminal_exec(engine: &str, id: &str) -> String {
    let cmd = format!("{engine} exec -it {id} /bin/sh");
    for term in ["kitty", "alacritty", "wezterm", "gnome-terminal", "xterm"] {
        let mut proc = std::process::Command::new(term);
        if term == "gnome-terminal" {
            proc.args(["--", "sh", "-c", &cmd]);
        } else {
            proc.args(["-e", "sh", "-c", &cmd]);
        }
        if proc.spawn().is_ok() {
            return format!("Opened shell via {term}");
        }
    }
    format!("Run in terminal: {cmd}")
}
