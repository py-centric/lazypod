// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Audit sink abstraction plus the append-only JSONL implementation.
//!
//! [`JsonlSink`] writes one hash-chained [`AuditRecord`](super::types::AuditRecord)
//! per line with `O_APPEND` semantics, optional fsync policies, size/time
//! based rotation, and crash-tolerant chain resume.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use async_trait::async_trait;
use chrono::Utc;
use thiserror::Error;

use super::chain::{compute_record_hash, scan_resume_path, ChainReport, ChainResume};
use super::types::{canonical_json, AuditRecord, GENESIS_HASH};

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

/// When to force the OS to flush written audit data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsyncPolicy {
    /// `sync_data` after every record (required for mutation trails).
    Always,
    /// `sync_data` after every `n` records.
    EveryN(u32),
    /// `sync_data` when at least `millis` elapsed since the last sync.
    IntervalMs(u64),
}

impl FsyncPolicy {
    /// True when this policy syncs after each individual write.
    #[must_use]
    pub fn is_always(self) -> bool {
        matches!(self, Self::Always)
    }
}

/// File rotation triggers for the JSONL sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotationPolicy {
    /// Rotate once the active file reaches this many bytes.
    pub max_bytes: u64,
    /// Additionally rotate when the UTC calendar day changes.
    pub daily: bool,
}

impl Default for RotationPolicy {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_FILE_BYTES,
            daily: false,
        }
    }
}

/// Default rotation ceiling: 64 MiB.
pub const DEFAULT_MAX_FILE_BYTES: u64 = 67_108_864;

/// Combined durability + rotation policy for [`JsonlSink`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonlPolicy {
    /// Flush behaviour per record.
    pub fsync: FsyncPolicy,
    /// Rotation triggers.
    pub rotation: RotationPolicy,
}

impl Default for JsonlPolicy {
    fn default() -> Self {
        Self {
            fsync: FsyncPolicy::EveryN(32),
            rotation: RotationPolicy::default(),
        }
    }
}

impl JsonlPolicy {
    /// Policy used by unit tests and self-tests: always fsync, small
    /// rotation ceiling so size rotation is exercisable quickly.
    #[must_use]
    pub fn testing() -> Self {
        Self {
            fsync: FsyncPolicy::Always,
            rotation: RotationPolicy {
                max_bytes: DEFAULT_MAX_FILE_BYTES,
                daily: false,
            },
        }
    }
}

struct ChainState {
    next_seq: u64,
    last_hash: String,
}

struct SinkInner {
    file: File,
    chain: ChainState,
    written_bytes: u64,
    unsynced_writes: u32,
    last_sync: Instant,
    opened_on_day: chrono::NaiveDate,
    last_error: Option<String>,
}

/// Append-only, hash-chained JSONL audit file.
pub struct JsonlSink {
    inner: Mutex<SinkInner>,
    path: PathBuf,
    policy: Mutex<JsonlPolicy>,
}

impl JsonlSink {
    /// Open (creating if needed) the audit file at `path` and resume its
    /// chain from whatever records already exist.
    ///
    /// A truncated final line from a previous crash is repaired by
    /// truncating back to the last complete record after warning.
    ///
    /// # Errors
    /// Returns [`AuditError`] when the file or its parent directory
    /// cannot be created, opened or scanned.
    pub fn open(path: PathBuf, policy: JsonlPolicy) -> Result<Self, AuditError> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(AuditError::Io)?;
            harden_dir(parent);
        }

        // Repair any truncated tail BEFORE opening in append mode so new
        // records never concatenate onto partial JSON.
        let scan = scan_resume_path(&path)?;
        if scan.truncated_tail {
            let file = File::options().write(true).open(&path)?;
            file.set_len(scan.good_offset)?;
            file.sync_all()?;
            tracing::warn!(
                path = %path.display(),
                kept_bytes = scan.good_offset,
                "audit file had a truncated tail; repaired to last complete record"
            );
        }

        let file = OpenOptions::new().create(true).append(true).open(&path)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let meta = file.metadata()?;
            let mut perms = meta.permissions();
            perms.set_mode(0o640);
            let _ = file.set_permissions(perms);
        }

        let written_bytes = std::fs::metadata(&path)?.len();
        let chain = match scan.resume {
            Some(ChainResume {
                last_seq,
                last_hash,
            }) => ChainState {
                next_seq: last_seq + 1,
                last_hash,
            },
            None => ChainState {
                next_seq: FIRST_SEQ,
                last_hash: GENESIS_HASH.to_owned(),
            },
        };

        Ok(Self {
            inner: Mutex::new(SinkInner {
                file,
                chain,
                written_bytes,
                unsynced_writes: 0,
                last_sync: Instant::now(),
                opened_on_day: Utc::now().date_naive(),
                last_error: None,
            }),
            path,
            policy: Mutex::new(policy),
        })
    }

    /// Snapshot the active policy (cheap: the struct is `Copy`).
    fn policy_snapshot(&self) -> JsonlPolicy {
        *self.policy.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replace the rotation policy at runtime (takes effect on the next
    /// record).
    pub fn set_rotation(&self, rotation: RotationPolicy) {
        let mut policy = self.policy.lock().unwrap_or_else(PoisonError::into_inner);
        policy.rotation = rotation;
    }

    /// Path of the active audit file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Digest of the newest record on disk, or genesis for empty chains.
    #[must_use]
    pub fn tail(&self) -> String {
        self.lock().chain.last_hash.clone()
    }

    /// Verify the ACTIVE file only (rotated segments need their own pass).
    ///
    /// # Errors
    /// Propagates filesystem errors.
    pub fn verify_active(&self) -> std::io::Result<ChainReport> {
        super::chain::verify_file(&self.path)
    }

    fn lock(&self) -> MutexGuard<'_, SinkInner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Rotate now: seal the current file under a timestamped name and
    /// seed a fresh chain from the sealed tail hash.
    ///
    /// # Errors
    /// Returns [`AuditError`] when sealing or reopening fails. The caller
    /// should treat the sink as degraded until health clears.
    pub fn rotate(&self) -> Result<(), AuditError> {
        let mut inner = self.lock();
        rotate_locked(&mut inner, &self.path)
    }

    fn sync_per_policy(inner: &mut SinkInner, policy: FsyncPolicy) -> std::io::Result<()> {
        match policy {
            FsyncPolicy::Always => inner.file.sync_data(),
            FsyncPolicy::EveryN(n) => {
                inner.unsynced_writes = inner.unsynced_writes.saturating_add(1);
                if inner.unsynced_writes >= n.max(1) {
                    inner.unsynced_writes = 0;
                    inner.file.sync_data()?;
                }
                Ok(())
            }
            FsyncPolicy::IntervalMs(millis) => {
                if inner.last_sync.elapsed().as_millis() >= u128::from(millis) {
                    inner.last_sync = Instant::now();
                    inner.file.sync_data()?;
                }
                Ok(())
            }
        }
    }
}

#[async_trait]
impl AuditSink for JsonlSink {
    async fn record(&self, mut record: AuditRecord) -> Result<(), AuditError> {
        let policy = self.policy_snapshot();
        let outcome = (|| -> Result<(), AuditError> {
            let mut inner = self.lock();

            record.seq = inner.chain.next_seq;
            record.prev_hash = inner.chain.last_hash.clone();
            record.hash = compute_record_hash(&record);
            let line = canonical_json(&record);

            let wrote = inner
                .file
                .write_all(line.as_bytes())
                .and_then(|()| inner.file.write_all(b"\n"));
            if let Err(err) = wrote {
                // Chain state intentionally not advanced: the failed line
                // must not leave a phantom link.
                inner.last_error = Some(err.to_string());
                return Err(AuditError::Io(err));
            }
            inner.written_bytes += line.len() as u64 + 1;

            if let Err(err) = Self::sync_per_policy(&mut inner, policy.fsync) {
                inner.last_error = Some(err.to_string());
                return Err(AuditError::Io(err));
            }

            // Record is durable: advance the chain.
            inner.chain.next_seq += 1;
            inner.chain.last_hash = record.hash;
            inner.last_error = None;

            let due = inner.written_bytes >= policy.rotation.max_bytes
                || (policy.rotation.daily && inner.opened_on_day != Utc::now().date_naive());
            if due {
                if let Err(err) = rotate_locked(&mut inner, &self.path) {
                    // The record itself is durable; the sink degrades until
                    // rotation can succeed again.
                    inner.last_error = Some(err.to_string());
                    return Err(err);
                }
            }
            Ok(())
        })();

        if outcome.is_err() {
            tracing::warn!(target: "audit_sink", path = %self.path.display(), "failed to persist audit record");
        }
        outcome
    }

    fn health(&self) -> SinkHealth {
        let inner = self.lock();
        if inner.last_error.is_some() {
            SinkHealth::Down
        } else {
            SinkHealth::Healthy
        }
    }

    async fn flush(&self) {
        if let Err(err) = self.lock().file.sync_data() {
            tracing::warn!(target: "audit_sink", error = %err, "audit flush failed");
        }
    }

    fn tail_hash(&self) -> Option<String> {
        Some(self.tail())
    }
}

/// Sequence number of the very first record in a chain.
pub const FIRST_SEQ: u64 = 1;

fn rotate_locked(inner: &mut SinkInner, path: &Path) -> Result<(), AuditError> {
    inner.file.sync_all()?;
    let sealed_to = sealed_path(path, Utc::now().timestamp_millis());
    std::fs::rename(path, &sealed_to)?;
    let fresh = OpenOptions::new().create(true).append(true).open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fresh.metadata()?.permissions();
        perms.set_mode(0o640);
        let _ = fresh.set_permissions(perms);
    }
    sync_parent_dir(path)?;

    // The new segment continues the same sequence space and links to the
    // sealed tail so cross-file tampering remains detectable.
    inner.file = fresh;
    inner.written_bytes = 0;
    inner.unsynced_writes = 0;
    inner.opened_on_day = Utc::now().date_naive();
    tracing::info!(sealed_to = %sealed_to.display(), "audit log rotated");
    Ok(())
}

/// Build `<stem>.<ts>.jsonl` beside the active file.
fn sealed_path(active: &Path, ts_ms: i64) -> PathBuf {
    let parent = active.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let stem = active
        .file_stem()
        .map_or_else(|| "audit".to_owned(), |s| s.to_string_lossy().into_owned());
    let extension = active
        .extension()
        .map_or_else(|| "jsonl".to_owned(), |e| e.to_string_lossy().into_owned());
    parent.join(format!("{stem}.{ts_ms}.{extension}"))
}

fn sync_parent_dir(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        if let Some(parent) = path.parent() {
            let dir = File::open(parent)?;
            dir.sync_all()?;
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

/// Best-effort directory hardening: drop group/other bits where supported.
fn harden_dir(dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::symlink_metadata(dir) {
            let mut perms = meta.permissions();
            let mode = perms.mode() & !0o027;
            perms.set_mode(mode);
            let _ = std::fs::set_permissions(dir, perms);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::types::{AuditEvent, GENESIS_HASH};
    use uuid::Uuid;

    fn sample(event: AuditEvent) -> AuditRecord {
        AuditRecord::pending(Uuid::nil(), "tester", "127.0.0.1", "ok", event)
    }

    fn scratch(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "lazypod-audit-sink-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[tokio::test]
    async fn test_records_form_verifiable_chain() {
        let dir = scratch("chain");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");

        for i in 0..5 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("step-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        assert_eq!(sink.health(), SinkHealth::Healthy);
        sink.flush().await;
        assert_eq!(sink.tail().len(), 64);
        drop(sink);

        let report = crate::audit::chain::verify_file(&path).expect("verify");
        assert!(report.is_clean(), "report: {report:?}");
        assert_eq!(report.records, 5);
        assert_eq!(report.first_seq, Some(1));
        assert_eq!(report.last_seq, Some(5));
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_genesis_prev_hash_on_first_record() {
        let dir = scratch("genesis");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");
        sink.record(sample(AuditEvent::ConfigLoaded {
            config_hash: "h".to_owned(),
        }))
        .await
        .expect("record");
        drop(sink);

        let raw = std::fs::read_to_string(&path).expect("read");
        assert_eq!(raw.lines().count(), 1);
        let parsed: AuditRecord = serde_json::from_str(raw.trim()).expect("parse");
        assert_eq!(parsed.prev_hash, GENESIS_HASH);
        assert_eq!(parsed.seq, 1);
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_flipped_content_byte_is_detected_as_mismatch() {
        let dir = scratch("flip");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");
        for i in 0..4 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("phase-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        drop(sink);

        tamper_line_value(&path, 2, "\"phase-1\"", "\"phase-X\"");
        let report = crate::audit::chain::verify_file(&path).expect("verify");
        assert_eq!(
            report.hash_mismatches,
            vec![2],
            "only the edited record may mismatch"
        );
        assert_eq!(report.records, 4);
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_deleted_line_produces_gap_and_broken_link() {
        let dir = scratch("delete");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");
        for i in 0..4 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("phase-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        drop(sink);

        delete_line(&path, 2);
        let report = crate::audit::chain::verify_file(&path).expect("verify");
        assert_eq!(report.gaps, vec![2], "missing seq reported");
        assert!(
            report.hash_mismatches.contains(&3),
            "successor lineage must break: {report:?}"
        );
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_truncated_tail_is_detected_on_verify_and_repaired_on_open() {
        let dir = scratch("trunc");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");
        for i in 0..3 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("phase-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        drop(sink);

        let original = std::fs::read_to_string(&path).expect("read");
        // Cut bytes off the tail so the final line is incomplete JSON
        // without its newline: a true crash-style truncation.
        let cut_at = original.len() - 20;
        std::fs::write(&path, &original[..cut_at]).expect("rewrite");

        let report = crate::audit::chain::verify_file(&path).expect("verify");
        assert!(report.truncated_tail, "truncation must be flagged");
        assert_eq!(report.records, 2);

        // Reopening repairs the file and resumes cleanly at seq 3.
        let resumed = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("reopen");
        resumed
            .record(sample(AuditEvent::Lifecycle {
                phase: "post-crash".to_owned(),
                detail: None,
            }))
            .await
            .expect("record");
        drop(resumed);

        let report = crate::audit::chain::verify_file(&path).expect("verify after repair");
        assert!(report.is_clean(), "{report:?}");
        assert_eq!((report.records, report.last_seq), (3, Some(3)));
        cleanup(&dir);
    }

    #[tokio::test]
    async fn test_size_rotation_seals_and_continues_chain() {
        let dir = scratch("rotate");
        let path = dir.join("audit.jsonl");
        let sink = JsonlSink::open(path.clone(), JsonlPolicy::testing()).expect("open");

        // Probe record establishes the real encoded line length so the
        // rotation threshold is deterministic regardless of encoding size.
        sink.record(sample(AuditEvent::Lifecycle {
            phase: "probe".to_owned(),
            detail: None,
        }))
        .await
        .expect("probe record");
        let line_len = std::fs::metadata(&path).expect("meta").len();

        // A ceiling just above two lines fires exactly one rotation, on
        // the third record: sealed segment holds seqs 1..=3 and the
        // active file continues at 4.
        sink.set_rotation(RotationPolicy {
            max_bytes: (line_len * 2) + 1,
            daily: false,
        });

        for i in 0..4 {
            sink.record(sample(AuditEvent::Lifecycle {
                phase: format!("run-{i}"),
                detail: None,
            }))
            .await
            .expect("record");
        }
        assert_eq!(sink.health(), SinkHealth::Healthy);
        drop(sink);

        let entries: Vec<PathBuf> = std::fs::read_dir(&dir)
            .expect("dir")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect();
        let sealed: Vec<&PathBuf> = entries.iter().filter(|p| *p != &path).collect();
        assert!(!sealed.is_empty(), "at least one sealed segment expected");

        let active_report = crate::audit::chain::verify_file(&path).expect("verify active");
        assert!(
            active_report.hash_mismatches.is_empty(),
            "{active_report:?}"
        );
        assert!(active_report.gaps.is_empty());
        assert_eq!(
            (active_report.first_seq, active_report.last_seq),
            (Some(4), Some(5))
        );

        let sealed_path = sealed[0];
        let sealed_report = crate::audit::chain::verify_file(sealed_path).expect("verify sealed");
        assert!(sealed_report.is_clean(), "{sealed_report:?}");
        assert_eq!(
            (sealed_report.records, sealed_report.last_seq),
            (3, Some(3))
        );
        assert_eq!(
            active_report.first_seq,
            sealed_report.last_seq.map(|s| s + 1)
        );
        cleanup(&dir);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_rotation_failure_marks_sink_down_then_recovers() {
        use std::os::unix::fs::PermissionsExt;

        let dir = scratch("down");
        let path = dir.join("audit.jsonl");
        let policy = JsonlPolicy {
            fsync: FsyncPolicy::Always,
            rotation: RotationPolicy {
                max_bytes: 200,
                daily: false,
            },
        };
        let sink = JsonlSink::open(path.clone(), policy).expect("open");

        sink.record(sample(AuditEvent::Lifecycle {
            phase: "before".to_owned(),
            detail: None,
        }))
        .await
        .expect("first record (rotation on writable dir succeeds)");
        assert_eq!(sink.health(), SinkHealth::Healthy);

        // A read-only directory makes the NEXT rename-based rotation fail
        // even though the append itself still works.
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555))
            .expect("chmod dir read-only");
        let refused = sink
            .record(sample(AuditEvent::Lifecycle {
                phase: "during".to_owned(),
                detail: None,
            }))
            .await;
        assert!(refused.is_err(), "rotation against read-only dir must fail");
        assert_eq!(sink.health(), SinkHealth::Down);

        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))
            .expect("restore dir perms");
        sink.record(sample(AuditEvent::Lifecycle {
            phase: "after".to_owned(),
            detail: None,
        }))
        .await
        .expect("record after recovery");
        assert_eq!(sink.health(), SinkHealth::Healthy);
        drop(sink);

        // Every persisted segment must remain verifiable.
        for entry in std::fs::read_dir(&dir).expect("dir") {
            let entry = entry.expect("entry");
            if entry.path().is_file() {
                let report = crate::audit::chain::verify_file(&entry.path()).expect("verify");
                assert!(
                    report.hash_mismatches.is_empty(),
                    "{}: {report:?}",
                    entry.path().display()
                );
            }
        }
        cleanup(&dir);
    }

    /// Replace character `from` with `to` inside the string VALUE of the
    /// nth (1-based) line without touching structural JSON bytes.
    /// Replace `needle` with `replacement` inside the nth (1-based) line,
    /// keeping the JSON structure intact so only the digest breaks.
    fn tamper_line_value(path: &Path, n: usize, needle: &str, replacement: &str) {
        let content = std::fs::read_to_string(path).expect("read");
        let mut lines: Vec<String> = content
            .lines()
            .map(std::string::ToString::to_string)
            .collect();
        let target = &mut lines[n - 1];
        *target = target.replacen(needle, replacement, 1);
        std::fs::write(path, lines.join("\n") + "\n").expect("write");
    }

    fn delete_line(path: &Path, n: usize) {
        let content = std::fs::read_to_string(path).expect("read");
        let lines: Vec<&str> = content.lines().collect();
        let kept: Vec<&str> = lines
            .iter()
            .enumerate()
            .filter(|(idx, _)| idx + 1 != n)
            .map(|(_, line)| *line)
            .collect();
        std::fs::write(path, kept.join("\n") + "\n").expect("write");
    }

    fn cleanup(dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
    }
}
