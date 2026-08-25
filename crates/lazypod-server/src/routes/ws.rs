// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! ADR-0004 minimal viable event stream: snapshot refresh and fan-out.
//!
//! A background loop polls [`command::snapshot`] on a fixed interval,
//! serializes the inventory payload canonically, and publishes it to the
//! [`AppState`] broadcast hub only when the content actually changed.
//! The volatile `generated_at` instant is deliberately excluded from the
//! compared payload so an unchanged inventory never wakes subscribers;
//! each published frame carries a fresh timestamp at wrap time instead:
//!
//! ```json
//! {"type":"snapshot","generated_at":"2026-08-26T00:00:00Z","data":{}}
//! ```
//!
//! Backpressure follows drop-oldest semantics end to end: the hub keeps
//! at most [`EVENT_HUB_CAPACITY`](crate::state::EVENT_HUB_CAPACITY)
//! payloads per subscriber, and every WebSocket client gets its own
//! bounded outbound queue; a consumer that cannot keep up is closed with
//! close code 1013 rather than ever blocking publishers or other
//! subscribers.

use std::time::Duration;

use anyhow::Context;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use lazypod_core::command::{self, SnapshotData};
use lazypod_core::models::{Container, Image, Network, Pod, Volume};
use serde::Serialize;
use tokio::sync::{broadcast, mpsc, watch};

use crate::state::AppState;

use super::support::ENGINE_CALL_TIMEOUT;

/// Environment variable overriding the snapshot refresh period (seconds).
pub const ENV_REFRESH_INTERVAL_SECS: &str = "LAZYPOD_REFRESH_INTERVAL_SECS";

/// Default snapshot refresh period when the environment is unset or invalid.
pub const DEFAULT_REFRESH_INTERVAL_SECS: u64 = 10;

/// `type` discriminator carried by every frame on the wire (ADR-0004
/// contract shared with the mobile client; text frames only).
pub const SNAPSHOT_FRAME_TYPE: &str = "snapshot";

/// Prometheus gauge tracking live `/api/v1/events` streams.
pub const ACTIVE_WS_STREAMS_GAUGE: &str = "lazypod_active_ws_streams";

/// Counter of snapshot frames pushed onto client queues.
pub const WS_SNAPSHOTS_SENT_TOTAL: &str = "ws_snapshots_sent_total";

/// Per-client outbound queue depth before the client is judged slow.
pub const CLIENT_QUEUE_CAPACITY: usize = 8;

/// Close code delivered when a client cannot drain its queue fast enough.
pub const CLOSE_SLOW_CONSUMER: u16 = 1013;

/// Close code delivered when the server cannot produce a first snapshot.
pub const CLOSE_INTERNAL_ERROR: u16 = 1011;

/// Interval between protocol-level keepalive pings.
const PING_INTERVAL: Duration = Duration::from_secs(20);

/// Grace window granted to a saturated queue before giving up on delivering
/// the slow-consumer close frame.
const SLOW_CLOSE_GRACE: Duration = Duration::from_secs(2);

// ─── Wire payloads ──────────────────────────────────────────────────────────

/// Inventory payload as seen by stream subscribers.
///
/// Field-for-field identical to the REST `SnapshotResponse` minus the
/// volatile `generated_at` instant: stability across polls is exactly what
/// makes change detection (and therefore dedup) possible. Serialization is
/// canonical because serde emits struct fields in declaration order.
#[derive(Debug, Serialize)]
struct SnapshotPayload<'a> {
    running: &'a [Container],
    stopped: &'a [Container],
    images: &'a [Image],
    volumes: &'a [Volume],
    networks: &'a [Network],
    pods: &'a [Pod],
    /// Descriptive failures for categories that degraded to empty lists.
    partial_errors: &'a [String],
}

/// Serialize the canonical, dedup-stable JSON form of a snapshot.
///
/// # Errors
/// Propagates serialization failures, which in practice cannot occur for
/// struct payloads (`serde_json` string maps are total).
pub(crate) fn serialize_payload(
    data: &SnapshotData,
    partial_errors: &[String],
) -> serde_json::Result<String> {
    serde_json::to_string(&SnapshotPayload {
        running: &data.running,
        stopped: &data.stopped,
        images: &data.images,
        volumes: &data.volumes,
        networks: &data.networks,
        pods: &data.pods,
        partial_errors,
    })
}

/// Wrap a canonical payload string into the full snapshot frame.
///
/// Returns `None` only if `payload_json` is not valid JSON, which would
/// indicate an internal serialization bug upstream of this call.
pub(crate) fn wrap_snapshot_frame(payload_json: &str) -> Option<String> {
    let data: serde_json::Value = serde_json::from_str(payload_json).ok()?;
    let frame = serde_json::json!({
        "type": SNAPSHOT_FRAME_TYPE,
        "generated_at": Utc::now(),
        "data": data,
    });
    Some(frame.to_string())
}

// ─── Refresh configuration ──────────────────────────────────────────────────

/// Parse a refresh period expressed in whole seconds.
///
/// Blank, unparsable, and zero values are rejected so callers can fall
/// back to the default instead of panicking inside `tokio`'s timer.
#[must_use]
fn parse_refresh_interval_secs(raw: &str) -> Option<Duration> {
    raw.trim()
        .parse::<u64>()
        .ok()
        .filter(|&secs| secs > 0)
        .map(Duration::from_secs)
}

/// Resolve the snapshot refresh period from `LAZYPOD_REFRESH_INTERVAL_SECS`,
/// defaulting to [`DEFAULT_REFRESH_INTERVAL_SECS`] when unset or invalid.
#[must_use]
pub fn refresh_interval_from_env() -> Duration {
    let Ok(raw) = std::env::var(ENV_REFRESH_INTERVAL_SECS) else {
        return Duration::from_secs(DEFAULT_REFRESH_INTERVAL_SECS);
    };
    if let Some(interval) = parse_refresh_interval_secs(&raw) {
        return interval;
    }
    tracing::warn!(
        value = %raw,
        env = ENV_REFRESH_INTERVAL_SECS,
        default_secs = DEFAULT_REFRESH_INTERVAL_SECS,
        "invalid refresh interval; using default"
    );
    Duration::from_secs(DEFAULT_REFRESH_INTERVAL_SECS)
}

// ─── Stream endpoint ────────────────────────────────────────────────────────

/// Route table for the event stream surface.
pub(super) fn router() -> Router<AppState> {
    Router::new().route("/events", get(events))
}

/// `GET /api/v1/events`: upgrade an authenticated request to the snapshot
/// stream. Bearer enforcement happened in the nest middleware before this
/// handler ran, so the upgrade itself is already authenticated.
async fn events(State(state): State<AppState>, upgrade: WebSocketUpgrade) -> Response {
    upgrade
        .on_failed_upgrade(|error| tracing::warn!(error = %error, "websocket upgrade aborted"))
        .on_upgrade(move |socket| handle_stream(socket, state))
}

/// Why a stream session ended; decides close-frame delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionEnd {
    /// Peer went away or the socket errored.
    Disconnected,
    /// Peer sent a close frame first.
    PeerClosed,
    /// The hub sender was dropped (server shutting down).
    HubClosed,
    /// The client could not drain its queue within the grace budget.
    SlowConsumer,
}

/// Track the connection for its whole lifetime and run the pump.
async fn handle_stream(socket: WebSocket, state: AppState) {
    metrics::gauge!(ACTIVE_WS_STREAMS_GAUGE).increment(1.0_f64);
    pump(socket, state).await;
    metrics::gauge!(ACTIVE_WS_STREAMS_GAUGE).decrement(1.0_f64);
}

/// Record one snapshot frame handed to a client queue.
fn record_snapshot_sent() {
    metrics::counter!(WS_SNAPSHOTS_SENT_TOTAL).increment(1_u64);
}

/// Enqueue an outbound message without ever blocking the pump.
///
/// Returns `false` when the queue is saturated (slow consumer) or the
/// writer is gone. A saturated queue gets one bounded grace window: a
/// client that is nearly caught up can free a slot instead of being
/// dropped over a single-frame burst.
async fn enqueue(queue: &mpsc::Sender<Message>, message: Message) -> bool {
    match queue.try_send(message.clone()) {
        Ok(()) => true,
        Err(mpsc::error::TrySendError::Full(_)) => {
            tokio::time::timeout(SLOW_CLOSE_GRACE, queue.send(message))
                .await
                .is_ok()
        }
        Err(mpsc::error::TrySendError::Closed(_)) => false,
    }
}

/// Connection pump: bootstrap frame, broadcast forwarding, keepalives.
///
/// Ordering discipline: subscribe to the hub FIRST, then fetch and send
/// the bootstrap snapshot, suppressing any queued broadcast whose payload
/// matches what was just delivered. Nothing published between the fetch
/// and the subscription is lost (it was queued), and nothing published
/// before it is duplicated (the payload guard eats the echo).
async fn pump(socket: WebSocket, state: AppState) {
    let (mut sink, mut source) = socket.split();
    let (queue_tx, mut queue_rx) = mpsc::channel::<Message>(CLIENT_QUEUE_CAPACITY);

    // Sole owner of the socket write half; drains the bounded queue so
    // producers never block on TCP backpressure directly.
    let writer = tokio::spawn(async move {
        while let Some(message) = queue_rx.recv().await {
            if sink.send(message).await.is_err() {
                break;
            }
        }
        let _ = sink.send(Message::Close(None)).await;
    });

    let mut broadcasts = state.event_hub().subscribe();

    // Authoritative bootstrap straight from the engines: clients never wait
    // up to one refresh period for their first view.
    let mut last_sent: Option<String> = None;
    match fetch_payload(&state).await {
        Ok(payload) => {
            push_payload(&queue_tx, &payload, &mut last_sent).await;
        }
        Err(error) => tracing::warn!(error = %error, "initial websocket snapshot unavailable"),
    }

    if last_sent.is_none() {
        // Without a first frame the contract cannot be honored at all.
        let close = Message::Close(Some(CloseFrame {
            code: CLOSE_INTERNAL_ERROR,
            reason: "snapshot unavailable".into(),
        }));
        let _ = queue_tx.send(close).await;
        drop(queue_tx);
        let _ = writer.await;
        return;
    }

    let end = stream_loop(
        &state,
        &queue_tx,
        &mut source,
        &mut broadcasts,
        &mut last_sent,
    )
    .await;

    if end == SessionEnd::SlowConsumer {
        tracing::info!("slow websocket consumer; closing with {CLOSE_SLOW_CONSUMER}");
        let close = Message::Close(Some(CloseFrame {
            code: CLOSE_SLOW_CONSUMER,
            reason: "slow consumer".into(),
        }));
        if queue_tx.try_send(close).is_err() {
            // Queue still saturated or writer gone: tear down now rather
            // than leak a stuck connection.
            writer.abort();
        }
    } else if end == SessionEnd::HubClosed {
        tracing::debug!("event hub closed; ending websocket session");
    }
    drop(queue_tx);
    let _ = writer.await;
}

/// Serialize, enqueue, and remember one authoritative payload.
///
/// Returns `false` only when the client is too slow to accept the frame;
/// a wrapping failure logs and reports success so one corrupt frame never
/// tears down an otherwise healthy stream.
async fn push_payload(
    queue: &mpsc::Sender<Message>,
    payload: &str,
    last_sent: &mut Option<String>,
) -> bool {
    let Some(frame) = wrap_snapshot_frame(payload) else {
        tracing::error!("event hub payload could not be wrapped into a snapshot frame");
        return true;
    };
    if !enqueue(queue, Message::text(frame)).await {
        return false;
    }
    record_snapshot_sent();
    *last_sent = Some(payload.to_owned());
    true
}

/// The select loop driving one live stream until it ends.
async fn stream_loop(
    state: &AppState,
    queue: &mpsc::Sender<Message>,
    source: &mut futures_util::stream::SplitStream<WebSocket>,
    broadcasts: &mut broadcast::Receiver<String>,
    last_sent: &mut Option<String>,
) -> SessionEnd {
    let mut pings =
        tokio::time::interval_at(tokio::time::Instant::now() + PING_INTERVAL, PING_INTERVAL);
    pings.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            biased;

            inbound = source.next() => match inbound {
                None | Some(Err(_)) => return SessionEnd::Disconnected,
                Some(Ok(Message::Close(_))) => return SessionEnd::PeerClosed,
                // Contract: clients stay quiet; protocol pings are answered
                // automatically by the socket layer while reading.
                Some(Ok(_)) => {}
            },

            _ = pings.tick() => {
                let ping = Message::Ping(Vec::new().into());
                if !enqueue(queue, ping).await {
                    return SessionEnd::SlowConsumer;
                }
            },

            push = broadcasts.recv() => match push {
                Ok(payload) => {
                    if last_sent.as_deref() == Some(payload.as_str()) {
                        continue;
                    }
                    if !push_payload(queue, &payload, last_sent).await {
                        return SessionEnd::SlowConsumer;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    // Drop-oldest struck this subscriber: heal immediately
                    // with a fresh authoritative snapshot instead of waiting
                    // for an unrelated change to un-dedup the stream.
                    tracing::warn!(
                        skipped,
                        "websocket subscriber lagged the hub; forcing authoritative resync"
                    );
                    match fetch_payload(state).await {
                        Ok(payload) => {
                            if !push_payload(queue, &payload, last_sent).await {
                                return SessionEnd::SlowConsumer;
                            }
                        }
                        Err(error) => {
                            tracing::warn!(
                                error = %error,
                                "lag resync snapshot unavailable; continuing"
                            );
                        }
                    }
                }
                Err(broadcast::error::RecvError::Closed) => return SessionEnd::HubClosed,
            },
        }
    }
}

/// Fetch one snapshot through the engine-call timeout budget and return
/// its canonical payload JSON.
async fn fetch_payload(state: &AppState) -> anyhow::Result<String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, TimeZone};

    fn fixture_data(generated_at: DateTime<Utc>) -> SnapshotData {
        SnapshotData {
            running: Vec::new(),
            stopped: Vec::new(),
            images: Vec::new(),
            volumes: Vec::new(),
            networks: Vec::new(),
            pods: Vec::new(),
            generated_at,
        }
    }

    #[test]
    fn test_payload_serialization_is_stable_across_generated_at() {
        let early = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        let late = Utc.with_ymd_and_hms(2027, 6, 15, 12, 30, 0).unwrap();
        let first = serialize_payload(&fixture_data(early), &[]).expect("serialize");
        let second = serialize_payload(&fixture_data(late), &[]).expect("serialize");
        assert_eq!(first, second, "generated_at must not leak into dedup key");
    }

    #[test]
    fn test_payload_serialization_exposes_partial_errors() {
        let data = fixture_data(Utc::now());
        let payload = serialize_payload(&data, &["Images: boom".to_owned()]).expect("serialize");
        let parsed: serde_json::Value = serde_json::from_str(&payload).expect("json");
        assert_eq!(
            parsed["partial_errors"],
            serde_json::json!(["Images: boom"])
        );
        assert_eq!(parsed["running"], serde_json::json!([]));
    }

    #[test]
    fn test_snapshot_frame_wraps_payload_with_type_and_timestamp() {
        let payload = serialize_payload(&fixture_data(Utc::now()), &[]).expect("serialize");
        let frame = wrap_snapshot_frame(&payload).expect("valid json wraps");
        let parsed: serde_json::Value = serde_json::from_str(&frame).expect("frame json");
        assert_eq!(parsed["type"], SNAPSHOT_FRAME_TYPE);
        assert!(parsed["generated_at"].is_string(), "timestamp required");
        assert_eq!(parsed["data"]["running"], serde_json::json!([]));
    }

    #[test]
    fn test_snapshot_frame_rejects_invalid_payload_json() {
        assert!(wrap_snapshot_frame("not json").is_none());
    }

    #[test]
    fn test_parse_refresh_interval_accepts_positive_seconds_only() {
        assert_eq!(
            parse_refresh_interval_secs("10"),
            Some(Duration::from_secs(10))
        );
        assert_eq!(
            parse_refresh_interval_secs(" 1 "),
            Some(Duration::from_secs(1))
        );
        assert_eq!(parse_refresh_interval_secs(""), None);
        assert_eq!(parse_refresh_interval_secs("abc"), None);
        assert_eq!(parse_refresh_interval_secs("0"), None);
        assert_eq!(parse_refresh_interval_secs("-3"), None);
    }

    #[test]
    fn test_default_refresh_interval_matches_constitutional_default() {
        assert_eq!(
            Duration::from_secs(DEFAULT_REFRESH_INTERVAL_SECS),
            Duration::from_secs(10)
        );
    }
}
