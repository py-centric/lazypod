use super::*;
use uuid::Uuid;

fn sample_record(event: AuditEvent) -> AuditRecord {
    AuditRecord::pending(Uuid::nil(), "tester", "127.0.0.1", "ok", event)
}

#[test]
fn test_roundtrip_every_variant() {
    let variants = vec![
        AuditEvent::ServerStart {
            version: "0.1.0".to_owned(),
            actions_feature: true,
            config_hash: "abc123".to_owned(),
            listen_addr: "127.0.0.1:8080".to_owned(),
        },
        AuditEvent::AuthSuccess {
            actor: "primary".to_owned(),
            auth_mode: "argon2id".to_owned(),
        },
        AuditEvent::AuthFailure {
            actor: None,
            reason: "missing_bearer".to_owned(),
        },
        #[cfg(feature = "actions")]
        AuditEvent::ActionAttempted {
            kind: "container".to_owned(),
            id: "c1".to_owned(),
            engine: "podman".to_owned(),
            action: "stop".to_owned(),
            reason: None,
            idempotency_key: Some("018f0000-0000-7000-8000-0000000000aa".to_owned()),
        },
        #[cfg(feature = "actions")]
        AuditEvent::ActionAccepted {
            kind: "pod".to_owned(),
            id: "p1".to_owned(),
            engine: "docker".to_owned(),
            action: "start".to_owned(),
            reason: None,
            idempotency_key: None,
        },
        #[cfg(feature = "actions")]
        AuditEvent::ActionRejected {
            kind: "image".to_owned(),
            id: "i1".to_owned(),
            engine: "podman".to_owned(),
            action: "remove".to_owned(),
            reason: Some("read-only build".to_owned()),
            idempotency_key: None,
        },
        AuditEvent::LogStreamOpened {
            kind: "container".to_owned(),
            id: "c9".to_owned(),
            engine: "mock".to_owned(),
            tail_cap: 100,
            duration_ms: None,
            close_reason: None,
        },
        AuditEvent::LogStreamClosed {
            kind: "container".to_owned(),
            id: "c9".to_owned(),
            engine: "mock".to_owned(),
            tail_cap: 100,
            duration_ms: Some(42),
            close_reason: Some("client gone".to_owned()),
        },
        AuditEvent::LockoutApplied {
            scope: "auth".to_owned(),
            key: "10.0.0.1".to_owned(),
        },
        AuditEvent::LockoutLifted {
            scope: "auth".to_owned(),
            key: "10.0.0.1".to_owned(),
        },
        AuditEvent::AuditWriteFailed {
            error_class: "io".to_owned(),
            queue_len: 7,
        },
        AuditEvent::ConfigLoaded {
            config_hash: "deadbeef".to_owned(),
        },
        AuditEvent::TokenEnrolled {
            token_id: "primary".to_owned(),
        },
        AuditEvent::TokenRotated {
            token_id: "primary".to_owned(),
        },
        AuditEvent::Lifecycle {
            phase: "selftest".to_owned(),
            detail: Some("chain verified".to_owned()),
        },
    ];

    // 15 declared variants; the three action_* payloads only exist
    // when the opt-in `actions` feature is compiled in.
    #[cfg(feature = "actions")]
    assert!(variants.len() >= 15, "every variant must be exercised");
    #[cfg(not(feature = "actions"))]
    assert!(variants.len() >= 12, "every variant must be exercised");

    for event in variants {
        let record = sample_record(event.clone());
        let json = serde_json::to_string(&record).expect("serialize");
        let parsed: AuditRecord = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, record, "roundtrip mismatch for {json}");
    }
}

#[test]
fn test_kind_tags_are_snake_case() {
    let json = serde_json::to_value(sample_record(AuditEvent::AuthSuccess {
        actor: "a".to_owned(),
        auth_mode: "argon2id".to_owned(),
    }))
    .expect("value");
    assert_eq!(json["event"]["kind"], "auth_success");

    let json = serde_json::to_value(sample_record(AuditEvent::ConfigLoaded {
        config_hash: "h".to_owned(),
    }))
    .expect("value");
    assert_eq!(json["event"]["kind"], "config_loaded");
}

#[test]
fn test_unknown_top_level_field_rejected() {
    let mut json = serde_json::to_value(sample_record(AuditEvent::ConfigLoaded {
        config_hash: "h".to_owned(),
    }))
    .expect("value");
    json["sneaky_extra"] = serde_json::Value::Bool(true);

    let parsed: Result<AuditRecord, _> = serde_json::from_value(json);
    assert!(parsed.is_err(), "unknown fields must be rejected");
}

#[test]
fn test_missing_required_field_rejected() {
    let mut json = serde_json::to_value(sample_record(AuditEvent::Lifecycle {
        phase: "x".to_owned(),
        detail: None,
    }))
    .expect("value");
    if let Some(obj) = json.as_object_mut() {
        obj.remove("actor");
    }
    let parsed: Result<AuditRecord, _> = serde_json::from_value(json);
    assert!(parsed.is_err(), "missing fields must be rejected");
}

#[test]
fn test_canonical_json_sorts_keys_deterministically() {
    let unsorted: serde_json::Value = serde_json::json!({
        "zebra": 1,
        "nested": { "y": [ {"b": 2, "a": 1} ], "x": 9 },
        "apple": "red"
    });
    let expected = r#"{"apple":"red","nested":{"x":9,"y":[{"a":1,"b":2}]},"zebra":1}"#;
    assert_eq!(canonical_json(&unsorted), expected);

    // Identical logical content built in a different order must yield
    // identical bytes.
    let reordered: serde_json::Value =
        serde_json::from_str(r#"{"apple":"red","zebra":1,"nested":{"y":[{"b":2,"a":1}],"x":9}}"#)
            .expect("parse");
    assert_eq!(canonical_json(&reordered), expected);
}

#[test]
fn test_canonical_json_of_record_is_stable() {
    let record = sample_record(AuditEvent::ServerStart {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        actions_feature: cfg!(feature = "actions"),
        config_hash: "cfg".to_owned(),
        listen_addr: "127.0.0.1:8080".to_owned(),
    });
    let first = canonical_json(&record);
    let second = canonical_json(&record);
    assert_eq!(first, second);
    assert!(first.contains(r#""v":1"#));
}

#[test]
fn test_pending_record_blanks_chain_fields_and_versions_schema() {
    let record = sample_record(AuditEvent::TokenEnrolled {
        token_id: "primary".to_owned(),
    });
    assert_eq!(record.v, AUDIT_SCHEMA_VERSION);
    assert_eq!(record.seq, 0);
    assert_eq!(record.hash, EMPTY_HASH);
    assert_eq!(record.prev_hash, EMPTY_HASH);
    assert_eq!(record.actor, "tester");
    assert_eq!(record.src_ip, "127.0.0.1");
}

#[test]
fn test_system_event_template() {
    let record = AuditRecord::system_event(
        "ok",
        AuditEvent::Lifecycle {
            phase: "boot".to_owned(),
            detail: None,
        },
    );
    assert_eq!(record.actor, "system");
    assert_eq!(record.src_ip, "local");
    assert_eq!(record.request_id, Uuid::nil());
}
