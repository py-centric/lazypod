// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Tamper-evident audit subsystem.
//!
//! Records follow a versioned schema ([`types`]) and form a per-file
//! SHA-256 hash chain: every line embeds the digest of its predecessor,
//! so silent tampering is detectable by replaying the chain.

// Type names mandated by the audit specification deliberately carry the
// `Audit` prefix (AuditRecord, AuditSink, AuditError); silence the
// repetition lint for this subtree only.
#![allow(clippy::module_name_repetitions)]

pub mod chain;
pub mod config;
pub mod gate;
pub mod redact;
pub mod sink;
pub mod types;
pub mod writer;
