// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Failsafe sink composition: primary backend with a local JSONL
//! fallback and a bounded replay backlog.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;

use super::FAILSAFE_BACKLOG_CAPACITY;
use crate::audit::sink::{AuditError, AuditSink, JsonlPolicy, JsonlSink, SinkHealth};
use crate::audit::types::AuditRecord;

/// Primary sink with a local JSONL fallback and replay backlog.
///
/// Health transitions: healthy while the primary persists; degraded when
/// records land only in the fallback; down when neither accepts writes.
/// Mutations gate on `Healthy`, so a degraded failsafe still fails closed
/// for mutating traffic while read paths continue.
pub struct FailSafeSink {
    primary: Arc<dyn AuditSink>,
    fallback: JsonlSink,
    health: AtomicU8,
    backlog: Mutex<VecDeque<AuditRecord>>,
}

impl FailSafeSink {
    /// Compose a failsafe around `primary`; `fallback_path` receives
    /// copies of any record the primary refuses.
    ///
    /// # Errors
    /// Propagates [`JsonlSink::open`] failures for the fallback file.
    pub fn new(
        primary: Arc<dyn AuditSink>,
        fallback_path: std::path::PathBuf,
        fallback_policy: JsonlPolicy,
    ) -> Result<Self, AuditError> {
        let fallback = JsonlSink::open(fallback_path, fallback_policy)?;
        let initial = fallback_primary_health(&primary);
        Ok(Self {
            primary,
            fallback,
            health: AtomicU8::new(initial.as_u8()),
            backlog: Mutex::new(VecDeque::with_capacity(FAILSAFE_BACKLOG_CAPACITY)),
        })
    }

    fn lock_backlog(&self) -> MutexGuard<'_, VecDeque<AuditRecord>> {
        self.backlog.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Park a record in the replay backlog, evicting the oldest entry
    /// when the ring is full. The guard lifetime is confined to this
    /// frame so no `MutexGuard` ever appears inside the async future.
    fn remember_for_replay(&self, record: AuditRecord) {
        let mut backlog = self.lock_backlog();
        if backlog.len() >= FAILSAFE_BACKLOG_CAPACITY {
            backlog.pop_front();
        }
        backlog.push_back(record);
    }

    /// Replay the backlog into the recovered primary, oldest first.
    ///
    /// Stops at the first failure and keeps the remainder queued.
    pub async fn drain(&self) -> usize {
        let mut replayed = 0;
        loop {
            let front = self.lock_backlog().pop_front();
            let Some(record) = front else {
                break;
            };
            if self.primary.record(record.clone()).await.is_ok() {
                replayed += 1;
            } else {
                self.lock_backlog().push_front(record);
                break;
            }
        }
        if replayed > 0 {
            tracing::info!(replayed, "audit backlog drained to recovered primary");
        }
        replayed
    }

    /// Records currently waiting for primary recovery.
    #[must_use]
    pub fn backlog_len(&self) -> usize {
        self.lock_backlog().len()
    }

    /// Path of the fallback JSONL file.
    #[must_use]
    pub fn fallback_path(&self) -> &std::path::Path {
        self.fallback.path()
    }
}

#[async_trait]
impl AuditSink for FailSafeSink {
    async fn record(&self, record: AuditRecord) -> Result<(), AuditError> {
        match self.primary.record(record.clone()).await {
            Ok(()) => {
                self.health
                    .store(SinkHealth::Healthy.as_u8(), Ordering::Relaxed);
                // Bind the backlog length first: a temporary guard inside
                // the `if` condition would be held across the await.
                let pending = !self.lock_backlog().is_empty();
                if pending {
                    self.drain().await;
                }
                Ok(())
            }
            Err(primary_err) => {
                tracing::warn!(
                    target: "audit",
                    error = %primary_err,
                    "primary audit sink failed; writing fallback"
                );

                self.remember_for_replay(record.clone());

                match self.fallback.record(record).await {
                    Ok(()) => {
                        self.health
                            .store(SinkHealth::Degraded.as_u8(), Ordering::Relaxed);
                        Ok(())
                    }
                    Err(fallback_err) => {
                        self.health
                            .store(SinkHealth::Down.as_u8(), Ordering::Relaxed);
                        tracing::error!(
                            target: "audit",
                            error = %fallback_err,
                            "fallback audit sink failed; record lost"
                        );
                        Err(fallback_err)
                    }
                }
            }
        }
    }

    fn health(&self) -> SinkHealth {
        SinkHealth::from_u8(self.health.load(Ordering::Relaxed))
    }

    async fn flush(&self) {
        self.primary.flush().await;
        self.fallback.flush().await;
    }

    fn tail_hash(&self) -> Option<String> {
        self.primary
            .tail_hash()
            .or_else(|| self.fallback.tail_hash())
    }
}

fn fallback_primary_health(primary: &Arc<dyn AuditSink>) -> SinkHealth {
    primary.health()
}
