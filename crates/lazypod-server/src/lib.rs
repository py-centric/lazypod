// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Headless REST server exposing [`lazypod_core`] operations over HTTP.
//!
//! The server is strictly read-only unless the opt-in `actions` cargo
//! feature is enabled at compile time. Every `/api/v1` route requires a
//! Bearer token whose Argon2id hash is provisioned on first boot. A
//! fail-closed audit gate rejects mutating verbs whenever the audit
//! pipeline is not healthy.

#![cfg_attr(test, allow(clippy::assert_is_empty))]

pub mod audit;
pub mod auth;
pub mod config;
pub mod error;
pub mod idempotency;
pub mod metrics;
pub mod middleware;
pub mod pairing;
pub mod ratelimit;
pub mod routes;
pub mod state;
pub mod tls;

/// Crate display name used by the version endpoint.
pub const SERVER_NAME: &str = "lazypod-server";

/// Wire protocol version advertised by the version endpoint.
pub const API_VERSION: &str = "v1";
