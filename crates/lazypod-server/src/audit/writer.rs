// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Bounded asynchronous writer pipeline between emitters and sinks.
//!
//! Producers never touch the filesystem: they hand records to an
//! [`AuditHandle`], which feeds a dedicated writer task over a bounded
//! `tokio::sync::mpsc` channel. Best-effort emissions are dropped (with a
//! counter bump) under pressure; mandatory emissions block on an
//! admission acknowledgement and surface [`AuditError`] when the pipeline
//! cannot guarantee persistence.
//!
//! [`FailSafeSink`] wraps a primary backend with a local JSONL fallback
//! and a bounded replay backlog so records survive transient outages.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::{mpsc, oneshot};

use super::sink::{AuditError, AuditSink, JsonlPolicy, JsonlSink, SinkHealth};
use super::types::AuditRecord;

/// Channel capacity shared by every writer task.
pub const AUDIT_QUEUE_CAPACITY: usize = 1024;

/// Backlog ceiling for the failsafe replay buffer.
pub const FAILSAFE_BACKLOG_CAPACITY: usize = 256;

/// How often the writer forces a flush even without traffic.
const FLUSH_INTERVAL: Duration = Duration::from_millis(500);

/// Ceiling for waiting on a mandatory emission acknowledgement.
const MANDATORY_ACK_TIMEOUT: Duration = Duration::from_secs(5);

/// Message carried from handles to the writer task.
enum Outbound {
    /// Fire-and-forget delivery.
    BestEffort(AuditRecord),
    /// Delivery that blocks the caller until the sink acknowledges.
    Mandatory {
        record: AuditRecord,
        ack: oneshot::Sender<Result<(), AuditError>>,
    },
}

/// Producer-side handle; cheap to clone and hand to middleware.
#[derive(Clone)]
pub struct AuditHandle {
    tx: Option<mpsc::Sender<Outbound>>,
    sink: Arc<dyn AuditSink>,
    dropped: Arc<AtomicU64>,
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

async fn writer_task(sink: Arc<dyn AuditSink>, mut rx: mpsc::Receiver<Outbound>) {
    let mut tick = tokio::time::interval(FLUSH_INTERVAL);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            biased;

            maybe = rx.recv() => match maybe {
                Some(Outbound::BestEffort(record)) => {
                    if let Err(err) = sink.record(record).await {
                        // Metrics seam: audit_events_written_total /
                        // audit_write_failures_total land here when the
                        // Prometheus exporter is wired up.
                        emit_write_failed_event(&sink, &err, queue_depth_of(&rx)).await;
                    }
                }
                Some(Outbound::Mandatory { record, ack }) => {
                    let result = sink.record(record).await;
                    // Durability before acknowledgement: mandatory records
                    // are flushed synchronously inside the loop.
                    sink.flush().await;
                    if let Err(err) = &result {
                        emit_write_failed_event(&sink, err, queue_depth_of(&rx)).await;
                    }
                    let _ = ack.send(result);
                }
                None => {
                    // Every handle dropped: seal the stream.
                    sink.flush().await;
                    break;
                }
            },

            ticked = tick.tick() => {
                let _ = ticked;
                sink.flush().await;
                // Metrics seam: gauge audit_queue_depth samples here.
            }
        }
    }
}

fn queue_depth_of(rx: &mpsc::Receiver<Outbound>) -> usize {
    let total = rx.max_capacity();
    total.saturating_sub(rx.capacity())
}

/// Emit a compensating `audit_write_failed` marker through the same
/// pipeline; failures here are swallowed (the failure is already logged
/// and recursion must be bounded).
async fn emit_write_failed_event(sink: &Arc<dyn AuditSink>, err: &AuditError, queue_len: usize) {
    let error_class = match err {
        AuditError::Io(_) => "io",
        AuditError::Unavailable(_) => "unavailable",
    };
    let event = super::types::AuditEvent::AuditWriteFailed {
        error_class: error_class.to_owned(),
        queue_len,
    };
    let record = AuditRecord::system_event("error", event);
    if let Err(second) = sink.record(record).await {
        tracing::debug!(target: "audit", error = %second, "compensating audit event also failed");
    }
}

// ─── Failsafe composition ───────────────────────────────────────────────────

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::AuditEvent;
    use std::sync::atomic::AtomicBool;
    use uuid::Uuid;

    /// Configurable double: captures records, optionally fails, and can
    /// report Degraded/Down health independently of writes.
    struct RecordingSink {
        captured: Mutex<Vec<AuditRecord>>,
        fail_writes: AtomicBool,
        forced_health: AtomicU8,
        sync_calls: AtomicU64,
    }

    impl RecordingSink {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                captured: Mutex::new(Vec::new()),
                fail_writes: AtomicBool::new(false),
                forced_health: AtomicU8::new(SinkHealth::Healthy.as_u8()),
                sync_calls: AtomicU64::new(0),
            })
        }

        fn set_fail(&self, fail: bool) {
            self.fail_writes.store(fail, Ordering::Relaxed);
        }

        fn captured_len(&self) -> usize {
            self.captured
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .len()
        }
    }

    #[async_trait]
    impl AuditSink for RecordingSink {
        async fn record(&self, record: AuditRecord) -> Result<(), AuditError> {
            if self.fail_writes.load(Ordering::Relaxed) {
                return Err(AuditError::Unavailable("injected failure".to_owned()));
            }
            self.captured
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(record);
            Ok(())
        }

        fn health(&self) -> SinkHealth {
            SinkHealth::from_u8(self.forced_health.load(Ordering::Relaxed))
        }

        async fn flush(&self) {
            self.sync_calls.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn sample(event: AuditEvent) -> AuditRecord {
        AuditRecord::pending(Uuid::nil(), "tester", "127.0.0.1", "ok", event)
    }

    async fn wait_for(predicate: impl Fn() -> bool, what: &'static str) {
        for _ in 0..200 {
            if predicate() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("condition not met in time: {what}");
    }

    #[tokio::test]
    async fn test_best_effort_records_reach_sink() {
        let sink = RecordingSink::new();
        let handle = AuditHandle::spawn(sink.clone());

        handle.emit_best_effort(sample(AuditEvent::ConfigLoaded {
            config_hash: "h".to_owned(),
        }));

        wait_for(|| sink.captured_len() == 1, "best-effort delivery").await;
        assert_eq!(handle.dropped_count(), 0);
    }

    #[tokio::test]
    async fn test_mandatory_record_is_acked_and_persisted() {
        let sink = RecordingSink::new();
        let handle = AuditHandle::spawn(sink.clone());

        handle
            .emit_mandatory(sample(AuditEvent::TokenEnrolled {
                token_id: "primary".to_owned(),
            }))
            .await
            .expect("mandatory admission");

        assert_eq!(sink.captured_len(), 1);
        assert!(sink.sync_calls.load(Ordering::Relaxed) >= 1, "flushed");
    }

    #[tokio::test]
    async fn test_saturated_queue_reports_down_for_mandatory() {
        // Build a handle whose single slot is occupied and whose writer is
        // absent, simulating a wedged pipeline.
        let sink = RecordingSink::new();
        let (tx, _rx_kept_alive) = mpsc::channel::<Outbound>(1);
        tx.try_send(Outbound::BestEffort(sample(AuditEvent::Lifecycle {
            phase: "filler".to_owned(),
            detail: None,
        })))
        .expect("fill the single slot");

        let handle = AuditHandle {
            tx: Some(tx),
            sink,
            dropped: Arc::new(AtomicU64::new(0)),
        };

        let outcome = handle
            .emit_mandatory(sample(AuditEvent::Lifecycle {
                phase: "blocked".to_owned(),
                detail: None,
            }))
            .await;
        assert!(matches!(outcome, Err(AuditError::Unavailable(_))));
        assert_eq!(handle.health(), SinkHealth::Down);
        assert_eq!(handle.queue_depth(), 1);
    }

    #[tokio::test]
    async fn test_disabled_handle_swallows_everything_and_stays_healthy() {
        let handle = AuditHandle::disabled();
        handle.emit_best_effort(sample(AuditEvent::Lifecycle {
            phase: "ignored".to_owned(),
            detail: None,
        }));
        handle
            .emit_mandatory(sample(AuditEvent::Lifecycle {
                phase: "ignored".to_owned(),
                detail: None,
            }))
            .await
            .expect("disabled mode admits");
        assert_eq!(handle.health(), SinkHealth::Healthy);
        assert_eq!(handle.dropped_count(), 0);
    }

    #[tokio::test]
    async fn test_failsafe_routes_to_fallback_when_primary_fails() {
        let dir = scratch_dir("fallback");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let primary = RecordingSink::new();
        primary.set_fail(true);

        let failsafe = FailSafeSink::new(
            primary.clone(),
            dir.join("fallback.jsonl"),
            JsonlPolicy::testing(),
        )
        .expect("failsafe");
        assert_eq!(failsafe.health(), SinkHealth::Healthy);

        failsafe
            .record(sample(AuditEvent::AuthSuccess {
                actor: "a".to_owned(),
                auth_mode: "argon2id".to_owned(),
            }))
            .await
            .expect("fallback accepted the record");
        assert_eq!(failsafe.health(), SinkHealth::Degraded);
        assert_eq!(failsafe.backlog_len(), 1);

        let raw = std::fs::read_to_string(dir.join("fallback.jsonl")).expect("fallback readable");
        assert!(raw.contains("auth_success"), "record landed in fallback");
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_failsafe_drains_backlog_after_recovery() {
        let dir = scratch_dir("drain");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let primary = RecordingSink::new();
        primary.set_fail(true);

        let failsafe = FailSafeSink::new(
            primary.clone(),
            dir.join("fallback.jsonl"),
            JsonlPolicy::testing(),
        )
        .expect("failsafe");

        for i in 0..3 {
            failsafe
                .record(sample(AuditEvent::Lifecycle {
                    phase: format!("outage-{i}"),
                    detail: None,
                }))
                .await
                .expect("fallback accepted");
        }
        assert_eq!(failsafe.backlog_len(), 3);

        primary.set_fail(false);
        let replayed = failsafe.drain().await;
        assert_eq!(replayed, 3);
        assert_eq!(failsafe.backlog_len(), 0);
        assert_eq!(primary.captured_len(), 3, "all records reached primary");
        assert_eq!(
            failsafe.health(),
            SinkHealth::Degraded,
            "health clears on next live record"
        );

        failsafe
            .record(sample(AuditEvent::Lifecycle {
                phase: "healthy-again".to_owned(),
                detail: None,
            }))
            .await
            .expect("live record");
        assert_eq!(failsafe.health(), SinkHealth::Healthy);
        cleanup(&dir);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_failsafe_reports_down_when_both_sinks_fail() {
        use std::os::unix::fs::PermissionsExt;

        let dir = scratch_dir("both-down");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let fb_dir = dir.join("fbdir");
        std::fs::create_dir_all(&fb_dir).expect("mkdir");

        let primary = RecordingSink::new();
        primary.set_fail(true);

        // Fallback rotates after every record: locking the directory
        // read-only later turns every fallback write into a failure.
        let failsafe = FailSafeSink::new(
            primary.clone(),
            fb_dir.join("fallback.jsonl"),
            JsonlPolicy {
                fsync: super::super::sink::FsyncPolicy::Always,
                rotation: super::super::sink::RotationPolicy {
                    max_bytes: 1,
                    daily: false,
                },
            },
        )
        .expect("failsafe");

        failsafe
            .record(sample(AuditEvent::Lifecycle {
                phase: "first".to_owned(),
                detail: None,
            }))
            .await
            .expect("fallback still writable");
        assert_eq!(failsafe.health(), SinkHealth::Degraded);

        std::fs::set_permissions(&fb_dir, std::fs::Permissions::from_mode(0o555))
            .expect("chmod fb dir read-only");
        let outcome = failsafe
            .record(sample(AuditEvent::Lifecycle {
                phase: "second".to_owned(),
                detail: None,
            }))
            .await;
        assert!(outcome.is_err(), "dual failure must propagate");
        assert_eq!(failsafe.health(), SinkHealth::Down);

        std::fs::set_permissions(&fb_dir, std::fs::Permissions::from_mode(0o755)).expect("restore");
        cleanup(&dir);
    }

    fn scratch_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "lazypod-writer-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }

    fn cleanup(dir: &std::path::Path) {
        let _ = std::fs::remove_dir_all(dir);
    }
}
