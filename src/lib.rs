// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Terminal UI library for managing Docker and Podman containers, pods, images, volumes, and networks.

#![allow(
    clippy::cast_precision_loss,
    clippy::missing_errors_doc,
    clippy::similar_names,
    clippy::too_many_lines,
    clippy::doc_markdown
)]
#![cfg_attr(test, allow(clippy::assert_is_empty))]

/// Typed UI action definitions dispatched by keyboard and mouse input.
pub mod action;
/// TUI application state machine and engine event handlers.
pub mod app;
/// Asynchronous event bus connecting background engine tasks to the TUI loop.
pub mod events;
/// Ratatui terminal rendering views and dialog overlays.
pub mod ui;
