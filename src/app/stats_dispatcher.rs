// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Asynchronous collector for host, container/pod, and volume disk usage stats.

use std::collections::HashMap;
use std::sync::Arc;

use lazypod_core::models::build_resource_stats_snapshot;

use crate::action::Action;
use crate::app::App;

/// Spawn a background task to collect host metrics and container/pod stats,
/// emitting [`Action::StatsUpdated`] on completion.
pub fn trigger_refresh_stats(app: &App) {
    let Some(tx) = app.action_tx.clone() else {
        return;
    };
    let engine = Arc::clone(&app.engine_client);
    let engines = app.get_active_engines();
    let pods = app.pods.clone();
    let mut containers = app.running.clone();
    containers.extend(app.stopped.clone());

    tokio::spawn(async move {
        let (host, raw_stats) = tokio::join!(
            engine.get_host_metrics(),
            engine.get_container_stats(&engines),
        );
        let snap =
            build_resource_stats_snapshot(host, &pods, &containers, raw_stats.unwrap_or_default());
        let _ = tx.send(Action::StatsUpdated(snap));
    });
}

/// Spawn a background task to measure disk usage (`du -sb`) for volume mountpoints.
pub fn trigger_volume_sizes(app: &App) {
    let Some(tx) = app.action_tx.clone() else {
        return;
    };
    let targets: Vec<(String, String)> = app
        .volumes
        .iter()
        .filter(|v| !v.mountpoint.is_empty())
        .map(|v| (v.name.clone(), v.mountpoint.clone()))
        .collect();
    if targets.is_empty() {
        return;
    }

    tokio::spawn(async move {
        let mut sizes = HashMap::with_capacity(targets.len());
        let mut set = tokio::task::JoinSet::new();
        for (name, path) in targets {
            set.spawn(async move {
                let mut cmd = tokio::process::Command::new("du");
                cmd.args(["-sb", &path]);
                let out =
                    tokio::time::timeout(std::time::Duration::from_millis(1500), cmd.output())
                        .await;
                if let Ok(Ok(output)) = out {
                    if output.status.success() {
                        let text = String::from_utf8_lossy(&output.stdout);
                        if let Some(bytes) = text
                            .split_whitespace()
                            .next()
                            .and_then(|s| s.parse::<u64>().ok())
                        {
                            return Some((name, bytes));
                        }
                    }
                }
                None
            });
        }
        while let Some(res) = set.join_next().await {
            if let Ok(Some((name, bytes))) = res {
                sizes.insert(name, bytes);
            }
        }
        if !sizes.is_empty() {
            let _ = tx.send(Action::VolumeSizesUpdated(sizes));
        }
    });
}

/// Trigger asynchronous unused volume prune across all active engines.
pub fn trigger_prune_volumes(app: &App) {
    let Some(tx) = app.action_tx.clone() else {
        return;
    };
    let engines = app.get_active_engines();
    let client = Arc::clone(&app.engine_client);
    tokio::spawn(async move {
        let ev = match client.prune_volumes(&engines).await {
            Ok(msg) => lazypod_core::event::CoreEvent::PruneComplete { message: msg },
            Err(e) => lazypod_core::event::CoreEvent::Error {
                message: e.to_string(),
            },
        };
        let _ = tx.send(ev.into());
    });
}

/// Trigger asynchronous unused network prune across all active engines.
pub fn trigger_prune_networks(app: &App) {
    let Some(tx) = app.action_tx.clone() else {
        return;
    };
    let engines = app.get_active_engines();
    let client = Arc::clone(&app.engine_client);
    tokio::spawn(async move {
        let ev = match client.prune_networks(&engines).await {
            Ok(msg) => lazypod_core::event::CoreEvent::PruneComplete { message: msg },
            Err(e) => lazypod_core::event::CoreEvent::Error {
                message: e.to_string(),
            },
        };
        let _ = tx.send(ev.into());
    });
}
