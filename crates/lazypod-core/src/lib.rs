// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Engine-agnostic core domain for Lazypod: resource models and typed
//! resource actions, usable from the TUI or any headless client.

#![allow(
    clippy::cast_precision_loss,
    clippy::missing_errors_doc,
    clippy::struct_field_names,
    clippy::similar_names,
    clippy::match_same_arms
)]
#![cfg_attr(test, allow(clippy::assert_is_empty))]

/// Headless core commands shared across TUI and server frontends.
pub mod command;
/// Container engine abstraction traits, local subprocess runner, and parsers.
pub mod engine;
/// Typed domain events emitted by core commands and actions.
pub mod event;
/// Serializable container, image, volume, network, pod, and stats models.
pub mod models;
/// Strongly typed resource actions and targets.
pub mod resource_action;

#[cfg(feature = "test-util")]
/// Deterministic mock engines and fixture helpers for testing.
pub mod testutil;

pub use engine::{parse_json_output, EngineClient, LocalEngines};
pub use models::{Container, Image, Network, Pod, PodContainer, PortMapping, SearchResult, Volume};
pub use resource_action::{ResourceAction, ResourceKind, ResourceRef};
