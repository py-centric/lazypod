// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! ADR-0004 stream contract tests driven by a real WebSocket client.
//!
//! Boots the fully layered router on a loopback TCP listener, runs the
//! snapshot refresh loop with a 1s period, and connects through
//! `tokio-tungstenite` so the upgrade handshake, bearer enforcement and
//! frame shapes are exercised end to end against real wire bytes.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use lazypod_core::testutil::MockEngine;
use lazypod_server::routes::ws;
use lazypod_server::state::AppState;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::AUTHORIZATION;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

use common::TEST_TOKEN;

/// Test budget for the authenticated handshake plus first frame.
const FIRST_FRAME_BUDGET: Duration = Duration::from_secs(2);

/// Silence window proving change-detection dedup (interval is 1000ms).
const QUIET_WINDOW: Duration = Duration::from_millis(300);

type WsStream = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// One isolated server: router + refresh loop bound to an ephemeral port.
struct TestServer {
    addr: SocketAddr,
    state: AppState,
    shutdown: tokio::sync::watch::Sender<bool>,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.shutdown.send(true);
    }
}

async fn spawn_server(period: Duration) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("binding ephemeral loopback listener");
    let addr = listener.local_addr().expect("resolved listener address");

    let phc = lazypod_server::auth::hash_secret(TEST_TOKEN).expect("production-param hashing");
    let verifier = lazypod_server::auth::AuthVerifier::from_stored_hash(phc);
    let state = AppState::new(Arc::new(MockEngine), vec!["mock".to_owned()], verifier);
    state.mark_config_loaded();

    let app = lazypod_server::routes::build_router(state.clone());

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    drop(ws::spawn_refresh_loop(state.clone(), period, shutdown_rx));

    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .expect("in-process api server");
    });

    TestServer {
        addr,
        state,
        shutdown: shutdown_tx,
    }
}

/// Open a WebSocket to `/api/v1/events`, optionally bearing credentials.
async fn connect(
    addr: SocketAddr,
    token: Option<&str>,
) -> Result<
    (
        WsStream,
        tokio_tungstenite::tungstenite::http::Response<Option<Vec<u8>>>,
    ),
    WsError,
> {
    let mut request = format!("ws://{addr}/api/v1/events")
        .into_client_request()
        .expect("valid ws:// handshake request");
    if let Some(token) = token {
        let value = format!("Bearer {token}")
            .parse()
            .expect("bearer header value");
        request.headers_mut().insert(AUTHORIZATION, value);
    }
    connect_async(request).await
}

/// Await the next TEXT frame, failing loudly on anything else.
async fn next_snapshot_text(stream: &mut WsStream, budget: Duration) -> String {
    let incoming = tokio::time::timeout(budget, stream.next())
        .await
        .unwrap_or_else(|_| panic!("no text frame arrived within {budget:?}"))
        .expect("stream stayed open while waiting for a text frame")
        .expect("stream did not error while waiting for a text frame");
    match incoming {
        Message::Text(text) => text.to_string(),
        other => panic!("unexpected non-text frame: {other:?}"),
    }
}

fn parse_frame(text: &str) -> Value {
    serde_json::from_str(text).expect("every snapshot frame is valid JSON")
}

#[tokio::test]
async fn authed_connect_receives_first_snapshot_within_two_seconds() {
    let server = spawn_server(Duration::from_secs(1)).await;
    let (mut stream, response) = connect(server.addr, Some(TEST_TOKEN))
        .await
        .expect("authenticated upgrade succeeds");
    assert_eq!(
        response.status(),
        tokio_tungstenite::tungstenite::http::StatusCode::SWITCHING_PROTOCOLS
    );

    let text = next_snapshot_text(&mut stream, FIRST_FRAME_BUDGET).await;
    let frame = parse_frame(&text);
    assert_eq!(frame["type"], "snapshot", "frame type tag is mandatory");
    assert!(
        frame["generated_at"].is_string(),
        "generated_at timestamp is mandatory"
    );
    let data = &frame["data"];
    assert!(data.is_object(), "data carries the authoritative payload");
    for collection in [
        "running", "stopped", "images", "volumes", "networks", "pods",
    ] {
        assert!(
            data[collection].is_array(),
            "data.{collection} mirrors the REST snapshot shape"
        );
    }
    assert_eq!(data["running"][0]["id"], "1", "MockEngine fixture present");
}

#[tokio::test]
async fn unchanged_inventory_stays_quiet_proving_dedup() {
    let server = spawn_server(Duration::from_secs(1)).await;
    let (mut stream, _) = connect(server.addr, Some(TEST_TOKEN))
        .await
        .expect("authenticated upgrade succeeds");

    let first = next_snapshot_text(&mut stream, FIRST_FRAME_BUDGET).await;

    // Ticks keep firing every second, but MockEngine state never changes
    // and generated_at is excluded from the dedup key: no frame may be
    // pushed inside the quiet window no matter how ticks align.
    let quiet = tokio::time::timeout(QUIET_WINDOW, stream.next()).await;
    match quiet {
        Err(_elapsed_ok_silence) => {}
        Ok(other) => panic!("frame pushed although nothing changed: {other:?}; first={first}"),
    }
}

#[tokio::test]
async fn anonymous_upgrade_is_rejected_401_before_handshake() {
    let server = spawn_server(Duration::from_secs(1)).await;
    let error = connect(server.addr, None)
        .await
        .expect_err("unauthenticated upgrades must fail");
    match error {
        WsError::Http(response) => {
            assert_eq!(
                response.status(),
                tokio_tungstenite::tungstenite::http::StatusCode::UNAUTHORIZED,
                "bearer gate rejects the upgrade before any 101"
            );
        }
        other => panic!("expected HTTP rejection during handshake, got: {other}"),
    }
}

#[tokio::test]
async fn hub_pushes_are_forwarded_as_wrapped_authoritative_frames() {
    let server = spawn_server(Duration::from_secs(1)).await;
    let (mut stream, _) = connect(server.addr, Some(TEST_TOKEN))
        .await
        .expect("authenticated upgrade succeeds");

    // Consume the bootstrap frame so the guard below observes a delta.
    let bootstrap = parse_frame(&next_snapshot_text(&mut stream, FIRST_FRAME_BUDGET).await);
    assert_eq!(bootstrap["type"], "snapshot");

    // Publish a distinctly different payload straight onto the hub.
    let probe = serde_json::json!({
        "running": [],
        "stopped": [],
        "images": [],
        "volumes": [],
        "networks": [],
        "pods": [{ "id": "hub-probe" }],
        "partial_errors": [],
    })
    .to_string();
    server
        .state
        .event_hub()
        .send(probe.clone())
        .expect("connected stream subscribes the hub");

    let forwarded = parse_frame(&next_snapshot_text(&mut stream, FIRST_FRAME_BUDGET).await);
    assert_eq!(forwarded["type"], "snapshot");
    assert!(
        forwarded["generated_at"].is_string(),
        "wrapper stamps a fresh generation instant"
    );
    assert_eq!(
        forwarded["data"]["pods"][0]["id"], "hub-probe",
        "the pushed payload arrives wrapped as an authoritative snapshot"
    );

    // And a second push of identical content must NOT produce a frame.
    server
        .state
        .event_hub()
        .send(probe)
        .expect("subscriber still attached");
    let quiet = tokio::time::timeout(QUIET_WINDOW, stream.next()).await;
    match quiet {
        Err(_elapsed_ok_silence) => {}
        Ok(dup) => panic!("duplicate payload was forwarded despite dedup: {dup:?}"),
    }

    // Finally a changed payload must break the silence.
    let mut changed = forwarded["data"].clone();
    changed["pods"] = serde_json::json!([{ "id": "hub-probe-2" }]);
    server
        .state
        .event_hub()
        .send(changed.to_string())
        .expect("subscriber still attached");
    let updated = parse_frame(&next_snapshot_text(&mut stream, FIRST_FRAME_BUDGET).await);
    assert_eq!(updated["data"]["pods"][0]["id"], "hub-probe-2");
}
