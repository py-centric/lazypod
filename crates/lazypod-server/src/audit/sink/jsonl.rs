// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Append-only JSONL implementation of the audit sink.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use async_trait::async_trait;
use chrono::Utc;

use super::policy::{FsyncPolicy, JsonlPolicy, RotationPolicy};
use super::traits::{AuditError, AuditSink, SinkHealth};
use crate::audit::chain::{compute_record_hash, scan_resume_path, ChainReport, ChainResume};
use crate::audit::types::{canonical_json, AuditRecord, GENESIS_HASH};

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
        crate::audit::chain::verify_file(&self.path)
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
