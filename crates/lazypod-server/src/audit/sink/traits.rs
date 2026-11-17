// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Sink contract: health states, error type, and the async trait every
//! audit backend implements.

use async_trait::async_trait;
use thiserror::Error;

use crate::audit::types::AuditRecord;

/// Health of an audit sink as observed by callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinkHealth {
    /// Accepting and persisting records normally.
    Healthy,
    /// Operating with reduced guarantees (for example, fsync failing).
    Degraded,
    /// Persisting nothing; callers must fail closed.
    Down,
}

impl SinkHealth {
    /// Wire/atomic representation.
    #[must_use]
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Healthy => 0,
            Self::Degraded => 1,
            Self::Down => 2,
        }
    }

    /// Inverse of [`SinkHealth::as_u8`].
    #[must_use]
    pub fn from_u8(value: u8) -> Self {
        match value {
            0 => Self::Healthy,
            1 => Self::Degraded,
            _ => Self::Down,
        }
    }
}

/// Errors surfaced by audit sinks.
#[derive(Debug, Error)]
pub enum AuditError {
    /// Filesystem failure while persisting a record.
    #[error("audit sink io failure: {0}")]
    Io(#[from] std::io::Error),
    /// The sink cannot currently accept records.
    #[error("audit sink unavailable: {0}")]
    Unavailable(String),
}

/// Async sink contract implemented by every audit backend.
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait AuditSink: Send + Sync {
    /// Persist one record; implementations stamp chain fields.
    ///
    /// # Errors
    /// Returns [`AuditError`] when the record could not be durably stored.
    async fn record(&self, record: AuditRecord) -> Result<(), AuditError>;

    /// Current health snapshot.
    fn health(&self) -> SinkHealth;

    /// Force pending durability work (fsync) to complete.
    async fn flush(&self);

    /// Digest of the most recently written record, when known.
    fn tail_hash(&self) -> Option<String> {
        None
    }
}
