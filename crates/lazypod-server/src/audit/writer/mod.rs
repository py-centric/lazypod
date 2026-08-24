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

pub mod failsafe;
pub mod handle;

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};

use crate::audit::sink::{AuditError, AuditSink};
use crate::audit::types::AuditRecord;

pub use failsafe::FailSafeSink;
pub use handle::AuditHandle;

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
    let event = crate::audit::types::AuditEvent::AuditWriteFailed {
        error_class: error_class.to_owned(),
        queue_len,
    };
    let record = AuditRecord::system_event("error", event);
    if let Err(second) = sink.record(record).await {
        tracing::debug!(target: "audit", error = %second, "compensating audit event also failed");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use async_trait::async_trait;
    use uuid::Uuid;

    use super::*;
    use crate::audit::sink::{FsyncPolicy, JsonlPolicy, RotationPolicy, SinkHealth};
    use crate::audit::types::{AuditEvent, AuditRecord};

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
                fsync: FsyncPolicy::Always,
                rotation: RotationPolicy {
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
