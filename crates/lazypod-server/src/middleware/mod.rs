// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! HTTP middleware stack pieces: request-id correlation, W3C trace
//! context propagation and bearer auth.

pub mod auth;
pub mod request_id;

pub use auth::require_bearer;
pub use request_id::{
    current_request_id, is_valid_request_id, parse_traceparent, propagate, RequestId, TraceContext,
    TRACEPARENT_HEADER,
};
