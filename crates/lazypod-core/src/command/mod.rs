// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Headless core commands shared by every frontend.
//!
//! Each function takes a [`crate::command::CommandCtx`] and performs exactly one engine
//! interaction, returning serializable data or errors. Frontends (the TUI
//! dispatcher, future IPC servers) adapt these into their own event types.

pub mod actions;
pub mod logs;
pub mod retry;
pub mod snapshot;

use std::sync::Arc;

use crate::engine::EngineClient;

pub use actions::{apply_action, image_history, inspect, search_images};
pub use logs::{container_logs, pod_logs};
pub use retry::{retry_with_backoff, retry_with_policy};
pub use snapshot::{snapshot, SnapshotData};

/// Shared context for headless core commands: the engine client plus the
/// list of engines to operate on.
pub struct CommandCtx {
    /// Engine client adapter used to execute container operations.
    pub client: Arc<dyn EngineClient>,
    /// Active engine binary names (for example `["podman", "docker"]`).
    pub engines: Vec<String>,
}

impl CommandCtx {
    /// Constructs a [`CommandCtx`] bound to `client` and `engines`.
    #[must_use]
    pub fn new(client: Arc<dyn EngineClient>, engines: Vec<String>) -> Self {
        Self { client, engines }
    }
}

#[cfg(test)]
#[cfg(test)]
mod tests;
