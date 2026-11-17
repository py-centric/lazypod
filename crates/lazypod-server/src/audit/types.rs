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
#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
