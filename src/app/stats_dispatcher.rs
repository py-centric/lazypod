// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Asynchronous collector for host and per-pod / per-container resource stats.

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
