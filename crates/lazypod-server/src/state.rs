// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Shared application state handed to every handler and middleware.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use lazypod_core::command::CommandCtx;
use lazypod_core::engine::EngineClient;

use crate::audit::writer::AuditHandle;
use crate::auth::AuthVerifier;

/// Placeholder resource deny list.
///
/// Reserved for future per-resource blocking policies. The current
/// implementation denies nothing; call sites stay forward-compatible by
/// consulting it before touching engines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DenyList;

impl DenyList {
    /// True when the given resource identifier is blocked from access.
    #[must_use]
    pub fn is_denied(self, _resource_id: &str) -> bool {
        false
    }
}

/// Subscriber capacity of the snapshot event hub (ADR-0004). Each
/// subscriber buffers at most this many payloads; overflow drops the
/// OLDEST queued payload, never blocking the publisher.
pub const EVENT_HUB_CAPACITY: usize = 16;

struct Inner {
    ctx: CommandCtx,
    auth: AuthVerifier,
    deny_list: DenyList,
    audit: AuditHandle,
    rate_limiter: Arc<crate::ratelimit::AuthRateLimiter>,
    /// Caps concurrent Argon2id verifications (each costs ~64 MiB).
    verify_permits: Arc<tokio::sync::Semaphore>,
    /// Replay guard keyed by the mutation `Idempotency-Key` header.
    idempotency: Arc<crate::idempotency::IdempotencyStore>,
    /// Snapshot event hub carrying canonical payload JSON (ADR-0004).
    event_hub: tokio::sync::broadcast::Sender<String>,
    /// Readiness flag: set once startup configuration finished resolving.
    config_loaded: AtomicBool,
    started_at: DateTime<Utc>,
}

/// Cheaply cloneable handle around the server's shared internals.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

impl AppState {
    /// Assemble state from an engine client, engine list and verifier.
    ///
    /// The audit handle starts in disabled mode (always healthy, discards
    /// everything); use [`AppState::new_with_audit`] to attach a live
    /// pipeline.
    #[must_use]
    pub fn new(client: Arc<dyn EngineClient>, engines: Vec<String>, auth: AuthVerifier) -> Self {
        Self::new_with_audit(client, engines, auth, AuditHandle::disabled())
    }

    /// Assemble state with an explicit audit pipeline handle.
    #[must_use]
    pub fn new_with_audit(
        client: Arc<dyn EngineClient>,
        engines: Vec<String>,
        auth: AuthVerifier,
        audit: AuditHandle,
    ) -> Self {
        let (event_hub, _hub_receiver) = tokio::sync::broadcast::channel(EVENT_HUB_CAPACITY);
        Self {
            inner: Arc::new(Inner {
                ctx: CommandCtx::new(client, engines),
                auth,
                deny_list: DenyList,
                audit,
                rate_limiter: Arc::new(crate::ratelimit::AuthRateLimiter::from_env()),
                verify_permits: Arc::new(tokio::sync::Semaphore::new(8)),
                idempotency: Arc::new(crate::idempotency::IdempotencyStore::new()),
                event_hub,
                config_loaded: AtomicBool::new(false),
                started_at: Utc::now(),
            }),
        }
    }

    /// Headless core command context shared by all endpoints.
    #[must_use]
    pub fn ctx(&self) -> &CommandCtx {
        &self.inner.ctx
    }

    /// Bearer-token verifier backed by the persisted Argon2id hash.
    #[must_use]
    pub fn auth(&self) -> &AuthVerifier {
        &self.inner.auth
    }

    /// Resource deny-list placeholder.
    #[must_use]
    pub fn deny_list(&self) -> DenyList {
        self.inner.deny_list
    }

    /// Audit pipeline handle for event emission and health gating.
    #[must_use]
    pub fn audit(&self) -> &AuditHandle {
        &self.inner.audit
    }

    /// Per-peer authentication failure tracker and lockout table.
    #[must_use]
    pub fn rate_limiter(&self) -> &Arc<crate::ratelimit::AuthRateLimiter> {
        &self.inner.rate_limiter
    }

    /// Replay guard consulted by every mutating endpoint.
    #[must_use]
    pub fn idempotency(&self) -> &Arc<crate::idempotency::IdempotencyStore> {
        &self.inner.idempotency
    }

    /// Snapshot event hub (ADR-0004).
    ///
    /// Carries canonical snapshot payload JSON strings; publishing when no
    /// client is connected is a harmless no-op. Cloning the sender is cheap.
    #[must_use]
    pub fn event_hub(&self) -> tokio::sync::broadcast::Sender<String> {
        self.inner.event_hub.clone()
    }

    /// Mark the readiness probe's config dependency as satisfied.
    ///
    /// Called by the entry point right after [`crate::config::
    /// ServerConfig::from_env`] resolves; defaults to `false` so a server
    /// that never finished loading never reports ready.
    pub fn mark_config_loaded(&self) {
        self.inner.config_loaded.store(true, Ordering::Relaxed);
    }

    /// Readiness verdict for the configuration dependency.
    #[must_use]
    pub fn config_loaded(&self) -> bool {
        self.inner.config_loaded.load(Ordering::Relaxed)
    }

    /// Acquire one of the bounded Argon2id verification slots.
    ///
    /// # Panics
    /// Panics if the semaphore is closed; it never is.
    ///
    /// # Errors
    /// Never fails; the closure is re-exported for convenience of callers
    /// that want `try_acquire` semantics instead.
    pub async fn acquire_verify_permit(&self) -> tokio::sync::OwnedSemaphorePermit {
        self.inner
            .verify_permits
            .clone()
            .acquire_owned()
            .await
            .expect("semaphore is never closed")
    }

    /// Instant the server process assembled its state.
    #[must_use]
    pub fn started_at(&self) -> DateTime<Utc> {
        self.inner.started_at
    }

    /// Server uptime in whole seconds.
    #[must_use]
    pub fn uptime_secs(&self) -> i64 {
        (Utc::now() - self.inner.started_at).num_seconds()
    }
}
