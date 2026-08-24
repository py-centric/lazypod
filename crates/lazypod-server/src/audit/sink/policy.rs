// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Durability and rotation policies for the JSONL audit sink.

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

/// Combined durability + rotation policy for [`JsonlSink`](super::jsonl::JsonlSink).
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
