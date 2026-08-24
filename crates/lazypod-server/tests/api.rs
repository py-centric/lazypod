// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! End-to-end router behavior over the deterministic mock engine
//! (default feature set: strictly read-only).

mod common;

use axum::http::{header, StatusCode};
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;

use common::{app, get, get_authed};

#[tokio::test]
async fn healthz_reports_alive() {
    let (status, body) = get(&app(), "/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "alive");
}

#[tokio::test]
async fn health_liveness_answers_fast_without_dependencies() {
    // Materialize the router first so the one-time credential hashing cost
    // of the shared harness never lands inside the measured window.
    let router = app();
    let started = std::time::Instant::now();
    let (status, body) = get(&router, "/health/liveness").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "alive");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "liveness must never wait on dependency checks"
    );
}

#[tokio::test]
async fn health_readiness_is_unauthed_and_reports_breakdown() {
    // No bearer token on purpose: probes must stay reachable unauthenticated.
    let (status, body) = get(&app(), "/health/readiness").await;

    // The test harness configures the non-resolvable `mock` engine and
    // leaves the config flag unset, so the aggregate must be not_ready 503
    // with a full per-dependency breakdown.
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "not_ready");

    let checks = body["checks"].as_array().expect("checks breakdown");
    let names: Vec<&str> = checks
        .iter()
        .map(|check| check["dependency"].as_str().expect("dependency name"))
        .collect();
    assert_eq!(
        names,
        vec!["engines", "audit_sink", "config"],
        "every dependency reported exactly once"
    );

    let engines = &checks[0];
    assert_eq!(engines["healthy"], false, "mock engine cannot resolve");
    assert_eq!(checks[1]["healthy"], true, "disabled audit is healthy");
    assert_eq!(checks[2]["healthy"], false, "config flag not marked");
}

#[tokio::test]
async fn healthz_echoes_inbound_v7_and_mints_when_absent() {
    let router = app();
    let inbound = Uuid::now_v7().to_string();

    let response = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .uri("/healthz")
                .header("x-request-id", &inbound)
                .body(axum::body::Body::empty())
                .expect("request"),
        )
        .await
        .expect("call");
    assert_eq!(
        response.headers().get("x-request-id").expect("echo"),
        &inbound,
        "valid v7 must be preserved verbatim"
    );

    let (_, fresh) = get(&router, "/healthz").await;
    let response = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .uri("/healthz")
                .body(axum::body::Body::empty())
                .expect("request"),
        )
        .await
        .expect("call");
    let echoed = response
        .headers()
        .get("x-request-id")
        .expect("minted id present")
        .to_str()
        .expect("ascii");
    assert!(lazypod_server::middleware::is_valid_request_id(echoed));
    let _ = fresh;
}

#[tokio::test]
async fn traceparent_is_echoed_and_request_id_stays_canonical() {
    let router = app();
    let traceparent = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

    let response = router
        .clone()
        .oneshot(
            axum::http::Request::builder()
                .uri("/healthz")
                .header("traceparent", traceparent)
                .body(axum::body::Body::empty())
                .expect("request"),
        )
        .await
        .expect("call");

    assert_eq!(
        response
            .headers()
            .get("traceparent")
            .map(|value| value.to_str().expect("ascii")),
        Some(traceparent),
        "valid trace context must echo back verbatim"
    );
    // x-request-id remains the canonical correlation identifier.
    let request_id = response
        .headers()
        .get("x-request-id")
        .expect("canonical id still present")
        .to_str()
        .expect("ascii");
    assert!(lazypod_server::middleware::is_valid_request_id(request_id));
}

#[tokio::test]
async fn invalid_traceparent_is_not_echoed() {
    let router = app();

    for bad in [
        "not-a-traceparent",
        "ff-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01",
        "00-zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz-b7ad6b7169203331-01",
        "00-00000000000000000000000000000000-b7ad6b7169203331-01",
    ] {
        let response = router
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/healthz")
                    .header("traceparent", bad)
                    .body(axum::body::Body::empty())
                    .expect("request"),
            )
            .await
            .expect("call");
        assert!(
            response.headers().get("traceparent").is_none(),
            "malformed {bad:?} must not propagate"
        );
    }

    // Absence stays absence.
    let response = router
        .oneshot(
            axum::http::Request::builder()
                .uri("/healthz")
                .body(axum::body::Body::empty())
                .expect("request"),
        )
        .await
        .expect("call");
    assert!(response.headers().get("traceparent").is_none());
}

#[tokio::test]
async fn version_reports_core_shape_without_capabilities_when_actions_off() {
    let (status, body) = get(&app(), "/version").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "lazypod-server");
    assert_eq!(body["api_version"], "v1");
    assert!(body["version"].is_string());

    if cfg!(not(feature = "actions")) {
        assert!(
            body.get("capabilities").is_none(),
            "capabilities must be omitted without the actions feature: {body}"
        );
    }
}

#[tokio::test]
async fn api_rejects_missing_token_with_problem_envelope() {
    let (status, body) = get(&app(), "/api/v1/snapshot").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // RFC 7807 core members.
    assert_eq!(body["type"], "about:blank");
    assert_eq!(body["title"], "Unauthorized");
    assert_eq!(body["status"], 401);
    assert!(body["detail"].is_string(), "envelope: {body}");
    // Extension members: stable machine code plus correlation id.
    assert_eq!(body["code"], "unauthorized");
    assert!(
        body["request_id"].is_string(),
        "envelope carries request id"
    );
    // Deprecated compat alias of `detail` for pre-RFC-7807 clients.
    assert_eq!(body["message"], body["detail"], "alias mirrors detail");
}

#[tokio::test]
async fn error_responses_use_problem_json_content_type() {
    let router = app();
    let request = axum::http::Request::builder()
        .uri("/api/v1/snapshot")
        .body(axum::body::Body::empty())
        .expect("request");
    let response = router.oneshot(request).await.expect("call");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
        Some("application/problem+json"),
        "failures must render application/problem+json"
    );
}

#[tokio::test]
async fn api_rejects_wrong_token() {
    let router = app();
    let request = axum::http::Request::builder()
        .uri("/api/v1/snapshot")
        .header(header::AUTHORIZATION, "Bearer definitely-not-the-token")
        .body(axum::body::Body::empty())
        .expect("request");
    let response = router.oneshot(request).await.expect("call");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn snapshot_shape_includes_generated_at_and_fixtures() {
    let (status, body) = get_authed(&app(), "/api/v1/snapshot").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["running"].as_array().expect("running").len(), 1);
    assert_eq!(body["running"][0]["id"], "1");
    assert_eq!(body["running"][0]["engine"], "mock");
    assert_eq!(body["stopped"].as_array().expect("stopped").len(), 0);
    assert_eq!(body["images"].as_array().expect("images").len(), 1);
    assert_eq!(body["images"][0]["id"], "img1");
    assert_eq!(body["volumes"][0]["name"], "vol1");
    assert_eq!(body["networks"][0]["id"], "n1");
    assert_eq!(body["pods"].as_array().expect("pods").len(), 0);
    assert!(body["generated_at"].is_string());
    assert_eq!(body["partial_errors"].as_array().expect("errors").len(), 0);
}

#[tokio::test]
async fn containers_default_pagination_envelope() {
    let (status, body) = get_authed(&app(), "/api/v1/containers").await;
    assert_eq!(status, StatusCode::OK);
    assert_paged_defaults(&body);
}

#[tokio::test]
async fn all_collection_endpoints_return_pages() {
    for uri in [
        "/api/v1/containers",
        "/api/v1/images",
        "/api/v1/volumes",
        "/api/v1/networks",
        "/api/v1/pods",
    ] {
        let (status, body) = get_authed(&app(), uri).await;
        assert_eq!(status, StatusCode::OK, "{uri} status");
        assert!(body["items"].is_array(), "{uri} items");
        assert!(body["total"].is_u64(), "{uri} total");
        assert!(body["limit"].is_u64(), "{uri} limit");
    }
}

#[tokio::test]
async fn limit_clamps_to_maximum() {
    let (status, body) = get_authed(&app(), "/api/v1/images?limit=99999").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["limit"], 500, "oversized limit clamped to 500");
}

#[tokio::test]
async fn zero_limit_is_bad_request() {
    let (status, body) = get_authed(&app(), "/api/v1/images?limit=0").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");
}

#[tokio::test]
async fn non_numeric_offset_is_bad_request() {
    let (status, body) = get_authed(&app(), "/api/v1/images?offset=abc").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");
}

#[tokio::test]
async fn unknown_engine_filter_is_bad_request() {
    // Security regression guard: unconfigured engine names must never reach
    // the engine layer, where they would become Command argv[0].
    let router = common::fixed_engine_app();

    let (status, body) = get_authed(&router, "/api/v1/containers?engine=other-engine").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");

    let (status, _) = get_authed(&router, "/api/v1/containers?engine=%2Fbin%2Fsh").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn engine_filter_drops_unmatched_resources() {
    let router = common::fixed_engine_app();

    // A CONFIGURED engine without matching resources still yields 200/empty.
    let (status, body) = get_authed(&router, "/api/v1/containers?engine=spare").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 0);
    assert_eq!(body["items"].as_array().expect("items").len(), 0);

    let (status, body) = get_authed(&router, "/api/v1/containers?engine=fixed").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["engine"], "fixed");

    // Comma-separated multi-engine scopes include the attributed engine.
    let (status, body) = get_authed(&router, "/api/v1/containers?engine=spare,fixed").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1);
}

#[tokio::test]
async fn container_logs_happy_path() {
    let (status, body) = get_authed(&app(), "/api/v1/containers/1/logs?engine=mock").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["logs"],
        Value::Array(vec![Value::String("mock logs".into())])
    );
}

#[tokio::test]
async fn container_logs_requires_engine_param() {
    let (status, body) = get_authed(&app(), "/api/v1/containers/1/logs").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");
}

#[tokio::test]
async fn container_logs_rejects_invalid_tail() {
    let (status, _) = get_authed(&app(), "/api/v1/containers/1/logs?engine=mock&tail=-3").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = get_authed(&app(), "/api/v1/containers/1/logs?engine=mock&tail=lots").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Oversized tails clamp silently instead of erroring.
    let (status, _) = get_authed(&app(), "/api/v1/containers/1/logs?engine=mock&tail=99999").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn pod_logs_happy_path() {
    let (status, body) = get_authed(&app(), "/api/v1/pods/p1/logs?engine=mock&tail=5").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["logs"],
        Value::Array(vec![Value::String("mock pod logs".into())])
    );
}

#[tokio::test]
async fn container_inspect_returns_output() {
    let (status, body) = get_authed(&app(), "/api/v1/containers/c7/inspect?engine=mock").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["output"], "{}");
}

#[tokio::test]
async fn image_history_returns_layers() {
    let (status, body) = get_authed(&app(), "/api/v1/images/img9/history?engine=mock").await;
    assert_eq!(status, StatusCode::OK);
    let history = body["history"].as_array().expect("history");
    assert!(!history.is_empty(), "fixture layers present");
}

#[tokio::test]
async fn image_search_requires_q_and_returns_results() {
    let (status, body) = get_authed(&app(), "/api/v1/images/search").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");

    let (status, body) = get_authed(&app(), "/api/v1/images/search?q=alpine").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["results"][0]["name"], "search_res");
}

#[tokio::test]
async fn invalid_identifiers_are_rejected_before_engine_calls() {
    // Leading dot violates the charset rule.
    let (status, body) = get_authed(&app(), "/api/v1/containers/.bad-id/logs?engine=mock").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");

    // Encoded space inside the path segment.
    let (status, _) = get_authed(&app(), "/api/v1/containers/bad%20id/logs?engine=mock").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Engine names pass through the same validation.
    let (status, _) = get_authed(&app(), "/api/v1/containers/1/logs?engine=.bad-engine").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn unknown_routes_render_404_envelopes() {
    let (status, body) = get(&app(), "/definitely-not-a-route").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "not_found");

    let (status, body) = get_authed(&app(), "/api/v1/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "not_found");

    // Unauthenticated probes of unknown API paths see the same 404 the
    // authenticated caller sees; route existence never leaks via 401.
    let (status, _) = get(&app(), "/api/v1/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

fn assert_paged_defaults(body: &Value) {
    assert_eq!(body["items"].as_array().expect("items").len(), 1);
    assert_eq!(body["total"], 1);
    assert_eq!(body["offset"], 0);
    assert_eq!(body["limit"], 100);
}
