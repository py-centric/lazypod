// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! HTTP middleware stack pieces: request-id correlation and bearer auth.

pub mod request_id;

pub use request_id::{current_request_id, is_valid_request_id, propagate, RequestId};
