// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

use std::time::Duration;

use anyhow::Context;
use lazypod_core::command;
use tokio::sync::watch;

use crate::state::AppState;

use super::support::ENGINE_CALL_TIMEOUT;
use super::ws::serialize_payload;

/// Fetch one snapshot through the engine-call timeout budget and return
/// its canonical payload JSON.
pub(super) async fn fetch_payload(state: &AppState) -> anyhow::Result<String> {
    let future = command::snapshot(state.ctx());
    let (data, partial_errors) = tokio::time::timeout(ENGINE_CALL_TIMEOUT, future)
        .await
        .context("snapshot refresh exceeded its time budget")??;
    serialize_payload(&data, &partial_errors).context("serializing the canonical snapshot payload")
}

/// Spawn the ADR-0004 snapshot refresh loop.
///
/// Every `period`, a fresh snapshot is fetched and compared against the
/// previously published payload; on an actual change the canonical JSON is
/// broadcast on the state's event hub. The first tick fires immediately so
/// the hub seeds without waiting one full period. Missed ticks are skipped
/// (never burst-replayed) after slow engine rounds. Resolves when the
/// shutdown watch flips to `true` or its sender is dropped.
///
/// # Panics
/// Panics when `period` is zero: `tokio`'s interval rejects zero periods
/// and a zero poll rate is always a caller bug.
#[must_use]
pub fn spawn_refresh_loop(
    state: AppState,
    period: Duration,
    mut shutdown: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    assert!(period > Duration::ZERO, "refresh period must be positive");
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(period);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut previous: Option<String> = None;
        loop {
            tokio::select! {
                _ = shutdown.changed() => break,
                _ = ticker.tick() => {
                    match fetch_payload(&state).await {
                        Ok(payload) => {
                            if previous.as_deref() == Some(payload.as_str()) {
                                continue;
                            }
                            // Publishing with no subscriber connected is a
                            // harmless no-op: connecting clients fetch their
                            // own authoritative bootstrap frame regardless.
                            let _broadcast = state.event_hub().send(payload.clone());
                            previous = Some(payload);
                        }
                        Err(error) => {
                            tracing::warn!(error = %error, "event stream refresh failed");
                        }
                    }
                }
            }
        }
        tracing::debug!("snapshot refresh loop stopped");
    })
}
