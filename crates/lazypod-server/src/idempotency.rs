// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Replay protection for non-idempotent mutation endpoints.
//!
//! Clients MUST send a UUID-formatted `Idempotency-Key` header on every
//! mutating request. The first admission of a key executes the operation;
//! any reuse of the same key within the retention window is answered with
//! `409 idempotency_conflict` instead of re-executing the mutation.
//!
//! The store is deliberately simple: an in-memory map from key to last-seen
//! instant guarded by a std mutex. Entries expire after [`IDEMPOTENCY_TTL`]
//! and the table never holds more than [`IDEMPOTENCY_MAX_ENTRIES`] keys;
//! when full, expired entries are swept first and the oldest live entries
//! are evicted so admission remains possible under sustained traffic.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a consumed idempotency key blocks replays.
pub const IDEMPOTENCY_TTL: Duration = Duration::from_hours(24);

/// Upper bound on tracked keys; bounds memory under adversarial traffic.
pub const IDEMPOTENCY_MAX_ENTRIES: usize = 10_000;

/// In-memory replay guard shared by every mutation handler.
#[derive(Debug)]
pub struct IdempotencyStore {
    entries: Mutex<HashMap<String, Instant>>,
    ttl: Duration,
    capacity: usize,
}

impl Default for IdempotencyStore {
    fn default() -> Self {
        Self::new()
    }
}

impl IdempotencyStore {
    /// Store with the production TTL (24h) and entry ceiling (10k).
    #[must_use]
    pub fn new() -> Self {
        Self::with_limits(IDEMPOTENCY_TTL, IDEMPOTENCY_MAX_ENTRIES)
    }

    /// Store with explicit limits; the seam tests rely on.
    #[must_use]
    pub fn with_limits(ttl: Duration, capacity: usize) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            ttl,
            capacity,
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Instant>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Admit `key` for execution.
    ///
    /// Returns `true` exactly once per key inside the retention window;
    /// `false` marks a replay that callers must answer with
    /// [`crate::error::ApiError::IdempotencyConflict`].
    pub fn try_admit(&self, key: &str) -> bool {
        let mut entries = self.lock();
        let now = Instant::now();

        // Expired entries leave the table before any decision is made so
        // the capacity bound applies to live keys only.
        entries.retain(|_, seen| now.duration_since(*seen) < self.ttl);

        if entries.contains_key(key) {
            // Refresh the timestamp: a hot key keeps blocking replays.
            entries.insert(key.to_owned(), now);
            return false;
        }

        while entries.len() >= self.capacity.max(1) {
            let oldest = entries
                .iter()
                .min_by_key(|(_, seen)| **seen)
                .map(|(key, _)| key.clone());
            match oldest {
                Some(victim) => {
                    entries.remove(&victim);
                }
                None => break,
            }
        }

        entries.insert(key.to_owned(), now);
        true
    }

    /// Number of live tracked keys; primarily a test and metrics seam.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// True when no keys are currently tracked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_first_admission_succeeds_once() {
        let store = IdempotencyStore::new();
        assert!(store.try_admit("018f0000-0000-7000-8000-00000000000a"));
        assert!(!store.try_admit("018f0000-0000-7000-8000-00000000000a"));
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn test_distinct_keys_are_independent() {
        let store = IdempotencyStore::new();
        assert!(store.try_admit("k1"));
        assert!(store.try_admit("k2"));
        assert!(!store.try_admit("k1"), "replay blocked");
        assert_eq!(store.len(), 2);
    }

    #[tokio::test]
    async fn test_expired_keys_are_admissible_again_async() {
        let store = IdempotencyStore::with_limits(Duration::from_millis(20), 100);
        assert!(store.try_admit("short-lived"));
        tokio::time::sleep(Duration::from_millis(40)).await;
        assert!(store.try_admit("short-lived"), "expired key must free up");
    }

    #[test]
    fn test_capacity_eviction_keeps_admission_possible() {
        let store = IdempotencyStore::with_limits(Duration::from_hours(1), 2);
        assert!(store.try_admit("a"));
        std::thread::sleep(Duration::from_millis(5));
        assert!(store.try_admit("b"));
        std::thread::sleep(Duration::from_millis(5));
        // Table is full; admitting `c` evicts the OLDEST live key (`a`).
        assert!(store.try_admit("c"));
        assert_eq!(store.len(), 2);
        assert!(!store.try_admit("b"), "recent survivor still blocks");
        assert!(store.try_admit("a"), "oldest victim freed its slot");
    }
}
