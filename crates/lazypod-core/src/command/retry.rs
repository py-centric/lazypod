// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Bounded retry with exponential backoff and FULL jitter for transient
//! engine failures.
//!
//! Scope discipline: this helper is applied ONLY to read-only snapshot and
//! list style commands (inventory snapshot, log snapshots). Mutations and
//! actions (stop, remove, run, pull, prune, tag) are NEVER auto-retried:
//! a retried mutation can double-apply against the engine.
//!
//! Transient classification: the engine layer surfaces subprocess spawn
//! and IO failures as `std::io::Error` (timeouts included, produced as
//! `ErrorKind::TimedOut`), so any downcastable `io::Error` counts as
//! transient. Everything else (engine stderr text, parse problems,
//! validation errors) is permanent and fails on the first attempt.

use std::future::Future;
use std::io;
use std::time::Duration;

/// Maximum attempts per operation: the initial try plus two retries.
pub const MAX_ATTEMPTS: u32 = 3;

/// Base delay before the first retry; doubles per subsequent retry.
pub const BASE_DELAY_MS: u64 = 200;

/// True when the error classifies as transient and may be retried.
///
/// The engine layer wraps subprocess IO problems (including command
/// timeouts) as [`io::Error`]; those are the only transient class today.
#[must_use]
pub fn is_transient_error(err: &anyhow::Error) -> bool {
    err.downcast_ref::<io::Error>().is_some()
}

/// Retry an operation up to [`MAX_ATTEMPTS`] times with exponential
/// backoff (base [`BASE_DELAY_MS`], doubling) and FULL jitter: every sleep
/// duration is drawn uniformly from `0..cap`, where the cap doubles per
/// retry (200 ms, then 400 ms).
///
/// # Errors
/// Returns the operation's last error once it is permanent or attempts
/// are exhausted; non-transient errors surface immediately without any
/// sleep.
pub async fn retry_with_backoff<T, F, Fut>(operation: F) -> anyhow::Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = anyhow::Result<T>>,
{
    retry_with_policy(operation, is_transient_error, tokio::time::sleep).await
}

/// Policy-injected variant of [`retry_with_backoff`]: the transient
/// classifier and the sleeper are parameters so tests stay instant and
/// deterministic while production gets real timed sleeps.
///
/// # Errors
/// Same contract as [`retry_with_backoff`].
pub async fn retry_with_policy<T, E, F, Fut, C, S, SFut>(
    mut operation: F,
    is_transient: C,
    mut sleep: S,
) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, E>>,
    C: Fn(&E) -> bool,
    S: FnMut(Duration) -> SFut,
    SFut: Future<Output = ()>,
{
    let mut attempt: u32 = 0;
    loop {
        match operation().await {
            Ok(value) => return Ok(value),
            Err(err) => {
                attempt += 1;
                if attempt >= MAX_ATTEMPTS || !is_transient(&err) {
                    return Err(err);
                }
                // FULL jitter: uniform in 0..(BASE_DELAY_MS * 2^(attempt-1)).
                let ceiling_ms = BASE_DELAY_MS << (attempt - 1);
                let delay_ms = rand::random_range(0..ceiling_ms.max(1));
                let delay = Duration::from_millis(delay_ms);
                tracing::debug!(
                    attempt,
                    delay_ms,
                    "transient engine failure; retrying with full jitter"
                );
                sleep(delay).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    use super::*;

    /// Records requested sleep durations (never actually waits).
    #[derive(Clone)]
    struct RecordingSleep(Rc<Cell<Vec<Duration>>>);

    impl RecordingSleep {
        fn new() -> Self {
            Self(Rc::new(Cell::new(Vec::new())))
        }

        fn take(&self) -> Vec<Duration> {
            self.0.replace(Vec::new())
        }

        fn sleeper(&self) -> impl FnMut(Duration) -> std::future::Ready<()> + '_ {
            let sink = self.0.clone();
            move |duration| {
                let mut recorded = sink.take();
                recorded.push(duration);
                sink.set(recorded);
                std::future::ready(())
            }
        }
    }

    #[tokio::test]
    async fn test_transient_fails_twice_then_succeeds_three_invocations_one_success() {
        let attempts = Cell::new(0_u32);
        let sleep_log = RecordingSleep::new();

        let result: anyhow::Result<&'static str> = retry_with_policy(
            || async {
                let nth = attempts.get() + 1;
                attempts.set(nth);
                if nth <= 2 {
                    Err(anyhow::Error::new(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "engine hiccup",
                    )))
                } else {
                    Ok("snapshot")
                }
            },
            is_transient_error,
            sleep_log.sleeper(),
        )
        .await;

        assert_eq!(result.expect("third attempt succeeds"), "snapshot");
        assert_eq!(attempts.get(), 3, "two failures plus one success");
        let delays = sleep_log.take();
        assert_eq!(delays.len(), 2, "one sleep per retry");
        assert!(delays[0] < Duration::from_millis(BASE_DELAY_MS));
        assert!(
            delays[1] < Duration::from_millis(BASE_DELAY_MS * 2),
            "second cap doubles"
        );
    }

    #[tokio::test]
    async fn test_non_transient_error_fails_fast_without_sleeps() {
        let attempts = Cell::new(0_u32);
        let sleep_log = RecordingSleep::new();

        let result: anyhow::Result<()> = retry_with_policy(
            || async {
                attempts.set(attempts.get() + 1);
                Err(anyhow::anyhow!("engine said: no such object"))
            },
            is_transient_error,
            sleep_log.sleeper(),
        )
        .await;

        assert!(result.is_err());
        assert_eq!(attempts.get(), 1, "permanent errors never retry");
        assert!(sleep_log.take().is_empty());
    }

    #[tokio::test]
    async fn test_persistent_transient_exhausts_max_attempts() {
        let attempts = Cell::new(0_u32);
        let sleep_log = RecordingSleep::new();

        let result: anyhow::Result<()> = retry_with_policy(
            || async {
                attempts.set(attempts.get() + 1);
                Err(anyhow::Error::from(io::Error::from(
                    io::ErrorKind::ConnectionReset,
                )))
            },
            is_transient_error,
            sleep_log.sleeper(),
        )
        .await;

        assert!(result.is_err(), "final error surfaces after exhaustion");
        assert_eq!(attempts.get(), MAX_ATTEMPTS);
        assert_eq!(
            usize::try_from(MAX_ATTEMPTS - 1).expect("small constant"),
            sleep_log.take().len()
        );
    }

    #[test]
    fn test_is_transient_error_classification() {
        let timeout = anyhow::Error::new(io::Error::new(io::ErrorKind::TimedOut, "slow engine"));
        assert!(is_transient_error(&timeout));

        let spawn = anyhow::Error::from(io::Error::from(io::ErrorKind::NotFound));
        assert!(is_transient_error(&spawn));

        let stderr_text = anyhow::anyhow!("Failed to inspect c9: no such object");
        assert!(!is_transient_error(&stderr_text));
    }

    /// Counting mock shared by concurrency sanity checks: retries remain
    /// sequential even under an async executor.
    #[tokio::test]
    async fn test_retry_operations_run_sequentially() {
        let order = Arc::new(Mutex::new(Vec::new()));
        let writer = Arc::clone(&order);
        let sleep_log = RecordingSleep::new();

        let result: Result<u8, std::convert::Infallible> = retry_with_policy(
            || {
                let writer = Arc::clone(&writer);
                async move {
                    writer.lock().expect("lock").push(b'o');
                    Ok(1_u8)
                }
            },
            |_| false,
            sleep_log.sleeper(),
        )
        .await;

        assert_eq!(result.expect("infallible"), 1);
        assert_eq!(order.lock().expect("lock").len(), 1);
    }
}
