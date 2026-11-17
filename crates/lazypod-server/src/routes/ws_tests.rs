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
        pod_groups: Vec::new(),
        ungrouped_containers: Vec::new(),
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
