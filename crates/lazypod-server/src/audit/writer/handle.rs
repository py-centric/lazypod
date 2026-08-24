// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Producer-side handle for the audit writer pipeline.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::{mpsc, oneshot};

use super::{writer_task, Outbound, AUDIT_QUEUE_CAPACITY, MANDATORY_ACK_TIMEOUT};
use crate::audit::sink::{AuditError, AuditSink, SinkHealth};
use crate::audit::types::AuditRecord;

/// Producer-side handle; cheap to clone and hand to middleware.
#[derive(Clone)]
pub struct AuditHandle {
    pub(super) tx: Option<mpsc::Sender<Outbound>>,
    pub(super) sink: Arc<dyn AuditSink>,
    pub(super) dropped: Arc<AtomicU64>,
}

// The `sink` field is deliberately omitted: the trait object carries no
// Debug payload worth exposing.
#[allow(clippy::missing_fields_in_debug)]
impl std::fmt::Debug for AuditHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuditHandle")
            .field("attached", &self.tx.is_some())
            .field("queue_depth", &self.queue_depth())
            .field("dropped", &self.dropped_count())
            .finish()
    }
}

impl AuditHandle {
    /// Spawn the writer task bound to `sink`.
    ///
    /// Must be called from within a tokio runtime context.
    #[must_use]
    pub fn spawn(sink: Arc<dyn AuditSink>) -> Self {
        let (tx, rx) = mpsc::channel(AUDIT_QUEUE_CAPACITY);
        tokio::spawn(writer_task(sink.clone(), rx));
        Self {
            tx: Some(tx),
            sink,
            dropped: Arc::new(AtomicU64::new(0)),
        }
    }

    /// A handle that discards everything and always reports healthy.
    ///
    /// Used by default state assembly and tests where auditing is not
    /// exercised; keeps call sites branch-free.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            tx: None,
            sink: Arc::new(NullSink),
            dropped: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Queue records for eventual persistence without blocking.
    ///
    /// When the bounded channel is saturated the record is dropped and
    /// the internal drop counter advances; this function never awaits.
    pub fn emit_best_effort(&self, record: AuditRecord) {
        let Some(tx) = &self.tx else {
            return;
        };
        match tx.try_send(Outbound::BestEffort(record)) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(_)) => {
                let drops = self.dropped.fetch_add(1, Ordering::Relaxed) + 1;
                // Metrics seam: counter audit_dropped_total.
                tracing::debug!(target: "audit", total_dropped = drops, "audit queue full; record dropped");
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                let drops = self.dropped.fetch_add(1, Ordering::Relaxed) + 1;
                tracing::warn!(target: "audit", total_dropped = drops, "audit writer gone; record dropped");
            }
        }
    }

    /// Persist one record with a durability acknowledgement.
    ///
    /// Resolves `Ok` once the sink has admitted and flushed the record;
    /// resolves `Err` immediately when the queue is saturated (treated as
    /// sink-down by callers) or when the acknowledgement times out.
    ///
    /// # Errors
    /// Returns [`AuditError::Unavailable`] on queue saturation or writer
    /// loss, or whatever the underlying sink reports.
    pub async fn emit_mandatory(&self, record: AuditRecord) -> Result<(), AuditError> {
        let Some(tx) = &self.tx else {
            return Ok(());
        };

        let (ack_tx, ack_rx) = oneshot::channel();
        match tx.try_send(Outbound::Mandatory {
            record,
            ack: ack_tx,
        }) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(_)) => {
                // Metrics seam: counter audit_dropped_total.
                return Err(AuditError::Unavailable("audit queue saturated".to_owned()));
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {
                return Err(AuditError::Unavailable(
                    "audit writer terminated".to_owned(),
                ));
            }
        }

        match tokio::time::timeout(MANDATORY_ACK_TIMEOUT, ack_rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) | Err(_) => Err(AuditError::Unavailable(
                "no acknowledgement from audit writer".to_owned(),
            )),
        }
    }

    /// Composite health: queue pressure plus sink self-report.
    #[must_use]
    pub fn health(&self) -> SinkHealth {
        if let Some(tx) = &self.tx {
            if tx.capacity() == 0 {
                return SinkHealth::Down;
            }
        }
        self.sink.health()
    }

    /// Records dropped at admission since boot.
    #[must_use]
    pub fn dropped_count(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Approximate number of records queued for the writer.
    #[must_use]
    pub fn queue_depth(&self) -> usize {
        self.tx.as_ref().map_or(0, |tx| {
            let total = tx.max_capacity();
            total.saturating_sub(tx.capacity())
        })
    }

    /// Force downstream durability work.
    pub async fn flush(&self) {
        self.sink.flush().await;
    }

    /// Digest of the newest persisted record, when the sink tracks one.
    #[must_use]
    pub fn tail_hash(&self) -> Option<String> {
        self.sink.tail_hash()
    }
}

/// Discarding sink backing [`AuditHandle::disabled`].
struct NullSink;

#[async_trait]
impl AuditSink for NullSink {
    async fn record(&self, _record: AuditRecord) -> Result<(), AuditError> {
        Ok(())
    }

    fn health(&self) -> SinkHealth {
        SinkHealth::Healthy
    }

    async fn flush(&self) {}
}
