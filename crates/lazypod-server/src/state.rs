// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Shared application state handed to every handler and middleware.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use lazypod_core::command::CommandCtx;
use lazypod_core::engine::EngineClient;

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

struct Inner {
    ctx: CommandCtx,
    auth: AuthVerifier,
    deny_list: DenyList,
    started_at: DateTime<Utc>,
}

/// Cheaply cloneable handle around the server's shared internals.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

impl AppState {
    /// Assemble state from an engine client, engine list and verifier.
    #[must_use]
    pub fn new(client: Arc<dyn EngineClient>, engines: Vec<String>, auth: AuthVerifier) -> Self {
        Self {
            inner: Arc::new(Inner {
                ctx: CommandCtx::new(client, engines),
                auth,
                deny_list: DenyList,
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
