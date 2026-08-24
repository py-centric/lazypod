// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Engine-agnostic core domain for Lazypod: resource models and typed
//! resource actions, usable from the TUI or any headless client.

pub mod models;
pub mod resource_action;

pub use models::{Container, Image, Network, Pod, PodContainer, PortMapping, SearchResult, Volume};
pub use resource_action::{ResourceAction, ResourceKind, ResourceRef};
