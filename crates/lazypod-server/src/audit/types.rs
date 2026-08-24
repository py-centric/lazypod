// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Audit event taxonomy and the hash-chained record schema.
//!
//! [`AuditRecord`] is the on-disk unit: a self-describing JSON line whose
//! `hash` field covers every other field (with `hash` itself blanked) plus
//! the predecessor's digest. [`AuditEvent`] is the tagged payload; the
//! `kind` tag uses `snake_case` names on the wire.

use serde::{Deserialize, Serialize};

/// Schema revision stamped on every record.
pub const AUDIT_SCHEMA_VERSION: u16 = 1;

/// Predecessor digest used by the very first record of a chain.
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Sentinel written into the `hash` slot while computing a record digest;
/// the digest therefore never covers itself.
pub const EMPTY_HASH: &str = "";

/// One tamper-evident audit line.
///
/// Chain fields (`seq`, `prev_hash`, `hash`) are assigned by the sink at
/// write time; producers fill only the descriptive fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditRecord {
    /// Schema revision; see [`AUDIT_SCHEMA_VERSION`].
    pub v: u16,
    /// Monotonic sequence number within the sink's chain.
    pub seq: u64,
    /// Wall-clock instant in milliseconds since the Unix epoch.
    pub ts_ms: i64,
    /// Request correlation id (`nil` UUID for process-level events).
    pub request_id: uuid::Uuid,
    /// Attributed principal or `system` for server-originated events.
    pub actor: String,
    /// Peer address or `local` for process-level events.
    pub src_ip: String,
    /// Tagged event payload.
    pub event: AuditEvent,
    /// Free-form outcome label (`ok`, `denied`, `error`, ...).
    pub outcome: String,
    /// Digest of the previous record (genesis-prefixed at chain start).
    pub prev_hash: String,
    /// This record's SHA-256 digest over all other fields.
    pub hash: String,
}

impl AuditRecord {
    /// Build a producer-side record with chain fields left blank for the
    /// sink to stamp.
    #[must_use]
    pub fn pending(
        request_id: uuid::Uuid,
        actor: impl Into<String>,
        src_ip: impl Into<String>,
        outcome: impl Into<String>,
        event: AuditEvent,
    ) -> Self {
        Self {
            v: AUDIT_SCHEMA_VERSION,
            seq: 0,
            ts_ms: chrono::Utc::now().timestamp_millis(),
            request_id,
            actor: actor.into(),
            src_ip: src_ip.into(),
            event,
            outcome: outcome.into(),
            prev_hash: EMPTY_HASH.to_owned(),
            hash: EMPTY_HASH.to_owned(),
        }
    }

    /// Process-level template: no request attribution, `system` actor.
    #[must_use]
    pub fn system_event(outcome: impl Into<String>, event: AuditEvent) -> Self {
        Self::pending(uuid::Uuid::nil(), "system", "local", outcome, event)
    }
}

/// Strongly typed audit payloads. The wire form carries a `kind` tag with
/// `snake_case` variant names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AuditEvent {
    /// Server booted and bound its listener.
    ServerStart {
        version: String,
        actions_feature: bool,
        config_hash: String,
        listen_addr: String,
    },
    /// Bearer credential accepted.
    AuthSuccess { actor: String, auth_mode: String },
    /// Credential absent, malformed or rejected.
    AuthFailure {
        actor: Option<String>,
        reason: String,
    },
    /// Mutating endpoint reached (pre-execution).
    ///
    /// The enum tag already owns the `kind` key on the wire, so this
    /// variant's resource kind is serialized as `resource_kind`.
    /// `idempotency_key` mirrors the request's `Idempotency-Key` header as
    /// a correlation detail; absent for traffic predating the guard.
    #[cfg(feature = "actions")]
    ActionAttempted {
        #[serde(rename = "resource_kind")]
        kind: String,
        id: String,
        engine: String,
        action: String,
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        idempotency_key: Option<String>,
    },
    /// Mutation executed successfully.
    #[cfg(feature = "actions")]
    ActionAccepted {
        #[serde(rename = "resource_kind")]
        kind: String,
        id: String,
        engine: String,
        action: String,
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        idempotency_key: Option<String>,
    },
    /// Mutation refused before or during execution.
    #[cfg(feature = "actions")]
    ActionRejected {
        #[serde(rename = "resource_kind")]
        kind: String,
        id: String,
        engine: String,
        action: String,
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        idempotency_key: Option<String>,
    },
    /// Log streaming session opened.
    ///
    /// Resource kind rides as `resource_kind`; see [`AuditEvent::ActionAttempted`].
    LogStreamOpened {
        #[serde(rename = "resource_kind")]
        kind: String,
        id: String,
        engine: String,
        tail_cap: usize,
        duration_ms: Option<u64>,
        close_reason: Option<String>,
    },
    /// Log streaming session finished.
    LogStreamClosed {
        #[serde(rename = "resource_kind")]
        kind: String,
        id: String,
        engine: String,
        tail_cap: usize,
        duration_ms: Option<u64>,
        close_reason: Option<String>,
    },
    /// Rate-limit lockout engaged for a scope/key pair.
    LockoutApplied { scope: String, key: String },
    /// Rate-limit lockout released.
    LockoutLifted { scope: String, key: String },
    /// A record could not be persisted; emitted best-effort.
    AuditWriteFailed {
        error_class: String,
        queue_len: usize,
    },
    /// Configuration resolved and hashed at boot.
    ConfigLoaded { config_hash: String },
    /// First-boot token provisioning completed.
    TokenEnrolled { token_id: String },
    /// Token replaced under the same identifier.
    TokenRotated { token_id: String },
    /// Generic lifecycle milestone (selftest, shutdown, ...).
    Lifecycle {
        phase: String,
        detail: Option<String>,
    },
}

/// Serialize `value` to JSON with object keys recursively sorted so byte
/// output is deterministic regardless of construction order.
///
/// Sorting is what makes hash chains stable across map implementations
/// and refactors that reorder struct fields.
#[must_use]
pub fn canonical_json<T: Serialize>(value: &T) -> String {
    let json = serde_json::to_value(value).unwrap_or(serde_json::Value::Null);
    serde_json::to_string(&sort_object_keys(json)).unwrap_or_else(|_| "null".to_owned())
}

/// Recursively rebuild [`serde_json::Value`] objects with sorted keys.
fn sort_object_keys(value: serde_json::Value) -> serde_json::Value {
    use serde_json::{Map, Value};
    match value {
        Value::Object(map) => {
            let sorted: std::collections::BTreeMap<String, Value> = map.into_iter().collect();
            Value::Object(
                sorted
                    .into_iter()
                    .map(|(key, val)| (key, sort_object_keys(val)))
                    .collect::<Map<String, Value>>(),
            )
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sort_object_keys).collect()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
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
        let reordered: serde_json::Value = serde_json::from_str(
            r#"{"apple":"red","zebra":1,"nested":{"y":[{"b":2,"a":1}],"x":9}}"#,
        )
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
}
