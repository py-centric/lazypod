// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Authentication throttling and lockout.
//!
//! Tracks bearer-auth failures per peer key (client IP). Repeated failures
//! lock the key out for a doubling window so a stolen-or-guessed token
//! cannot be probed indefinitely, and correct credentials cannot quietly
//! ride through while an attacker probes from the same address. Lockout
//! state is in-process by design: restarting the server clears it, and
//! every transition is mirrored to the audit ledger by the caller.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Environment variable: failures within the window before lockout.
pub const ENV_MAX_FAILURES: &str = "LAZYPOD_RATELIMIT_AUTH_FAILURES";

/// Environment variable: first lockout duration in seconds.
pub const ENV_LOCKOUT_BASE_SECS: &str = "LAZYPOD_RATELIMIT_LOCKOUT_BASE_SECS";

/// Failures allowed inside the window before a key locks.
#[allow(clippy::duration_suboptimal_units)] // from_minutes is not stable
pub const DEFAULT_MAX_FAILURES: u32 = 5;

/// Duration of the first lockout, doubled per repeat offense.
#[allow(clippy::duration_suboptimal_units)]
pub const DEFAULT_LOCKOUT_BASE: Duration = Duration::from_secs(60);

/// Hard cap on any single lockout window.
#[allow(clippy::duration_suboptimal_units)]
pub const MAX_LOCKOUT: Duration = Duration::from_secs(900);

/// Failure window before counters reset for a well-behaved key.
#[allow(clippy::duration_suboptimal_units)]
const FAILURE_WINDOW: Duration = Duration::from_secs(900);

/// Outcome of presenting credentials for a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockState {
    /// Credentials may be verified normally.
    Open,
    /// Key is locked out; reject without running Argon2id.
    Locked { remaining: Duration },
}

#[derive(Debug, Default)]
struct Entry {
    failures: u32,
    /// Last failure inside [`FAILURE_WINDOW`].
    last_failure: Option<Instant>,
    /// Current lockout expiry, if locked.
    locked_until: Option<Instant>,
    /// Completed lockouts; drives the doubling schedule.
    offenses: u32,
}

/// In-process failure tracker and lockout table.
#[derive(Debug, Default)]
pub struct AuthRateLimiter {
    entries: std::sync::Mutex<HashMap<String, Entry>>,
    max_failures: u32,
    lockout_base: Duration,
}

impl AuthRateLimiter {
    /// Build a limiter with thresholds resolved from the environment.
    #[must_use]
    pub fn from_env() -> Self {
        let max_failures = std::env::var(ENV_MAX_FAILURES)
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|v| *v > 0)
            .unwrap_or(DEFAULT_MAX_FAILURES);
        let lockout_base = std::env::var(ENV_LOCKOUT_BASE_SECS)
            .ok()
            .and_then(|v| v.parse().ok())
            .map(Duration::from_secs)
            .filter(|v| !v.is_zero())
            .unwrap_or(DEFAULT_LOCKOUT_BASE);
        Self::new(max_failures, lockout_base)
    }

    /// Build a limiter with explicit thresholds (tests, embedders).
    #[must_use]
    pub fn new(max_failures: u32, lockout_base: Duration) -> Self {
        Self {
            entries: std::sync::Mutex::new(HashMap::new()),
            max_failures,
            lockout_base,
        }
    }

    /// Current lock state for `key`, expiring stale locks lazily.
    ///
    /// Returns `true` alongside the remaining duration when the caller
    /// should emit a `lockout_lifted` audit event (transition frame only).
    #[must_use]
    /// # Panics
    /// Panics only if the internal mutex is poisoned, which cannot happen:
    /// no lock guard ever panics while held.
    pub fn state(&self, key: &str) -> (LockState, bool) {
        let mut entries = self.entries.lock().expect("ratelimit mutex");
        let Some(entry) = entries.get_mut(key) else {
            return (LockState::Open, false);
        };
        if let Some(until) = entry.locked_until {
            if Instant::now() < until {
                return (
                    LockState::Locked {
                        remaining: until - Instant::now(),
                    },
                    false,
                );
            }
            entry.locked_until = None;
            return (LockState::Open, true);
        }
        // Expire stale failure windows opportunistically.
        if let Some(last) = entry.last_failure {
            if last.elapsed() > FAILURE_WINDOW && entry.locked_until.is_none() {
                entry.failures = 0;
                entry.offenses = 0;
            }
        }
        (LockState::Open, false)
    }

    /// Record an authentication failure; locks the key at the threshold.
    ///
    /// Returns `true` when this failure engaged a NEW lockout (the caller
    /// emits `LockoutApplied`).
    /// # Panics
    /// Panics only if the internal mutex is poisoned, which cannot happen:
    /// no lock guard ever panics while held.
    pub fn record_failure(&self, key: &str) -> bool {
        let mut entries = self.entries.lock().expect("ratelimit mutex");
        let entry = entries.entry(key.to_owned()).or_default();
        entry.failures += 1;
        entry.last_failure = Some(Instant::now());
        if entry.failures >= self.max_failures && entry.locked_until.is_none() {
            entry.offenses += 1;
            let shift = entry.offenses.saturating_sub(1).min(4);
            let duration = self.lockout_base.saturating_mul(1 << shift);
            let duration = duration.min(MAX_LOCKOUT);
            entry.locked_until = Some(Instant::now() + duration);
            entry.failures = 0;
            return true;
        }
        false
    }

    /// Record a successful verification; clears the failure window.
    /// # Panics
    /// Panics only if the internal mutex is poisoned, which cannot happen:
    /// no lock guard ever panics while held.
    pub fn record_success(&self, key: &str) {
        let mut entries = self.entries.lock().expect("ratelimit mutex");
        if let Some(entry) = entries.get_mut(key) {
            entry.failures = 0;
            entry.last_failure = None;
        }
    }
}

#[cfg(test)]
#[allow(clippy::duration_suboptimal_units)]
mod tests {
    use super::*;

    #[test]
    fn test_locks_at_threshold_and_expires_with_doubling() {
        let limiter = AuthRateLimiter::new(3, Duration::from_millis(50));
        assert!(!limiter.record_failure("ip-a"));
        assert!(!limiter.record_failure("ip-a"));
        assert!(limiter.record_failure("ip-a"), "third failure locks");

        let (state, lifted) = limiter.state("ip-a");
        assert!(matches!(state, LockState::Locked { .. }));
        assert!(!lifted);

        std::thread::sleep(Duration::from_millis(60));
        let (state, lifted) = limiter.state("ip-a");
        assert_eq!(state, LockState::Open);
        assert!(lifted, "expiry must surface exactly one lift transition");

        // Repeat offense doubles: 100ms this time.
        assert!(!limiter.record_failure("ip-a"));
        assert!(!limiter.record_failure("ip-a"));
        assert!(limiter.record_failure("ip-a"));
        let (state, _) = limiter.state("ip-a");
        assert!(
            matches!(state, LockState::Locked { remaining } if remaining > Duration::from_millis(80))
        );
    }

    #[test]
    fn test_success_resets_failures() {
        let limiter = AuthRateLimiter::new(2, Duration::from_secs(60));
        assert!(!limiter.record_failure("ip-b"));
        limiter.record_success("ip-b");
        assert!(!limiter.record_failure("ip-b"));
        let (state, _) = limiter.state("ip-b");
        assert_eq!(state, LockState::Open);
    }

    #[test]
    fn test_keys_are_independent() {
        let limiter = AuthRateLimiter::new(2, Duration::from_secs(60));
        assert!(!limiter.record_failure("ip-c"));
        let (state, _) = limiter.state("ip-d");
        assert_eq!(state, LockState::Open);
    }
}
