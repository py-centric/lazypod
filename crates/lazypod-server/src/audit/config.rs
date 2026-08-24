// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Audit sink configuration resolved from the environment, plus the
//! hardening checks and startup self-test that gate server boot.
//!
//! Sinks are local-only by design (see ADR-0005); forwarding the chain
//! off-host is a documented deferred decision.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Environment variable selecting the audit directory.
pub const ENV_AUDIT_DIR: &str = "LAZYPOD_AUDIT_DIR";

/// Environment variable selecting the fsync policy.
pub const ENV_AUDIT_FSYNC: &str = "LAZYPOD_AUDIT_FSYNC";

/// Environment variable forcing a failing sink (test injection).
pub const ENV_AUDIT_SINK: &str = "LAZYPOD_AUDIT_SINK";

/// Default audit directory when the environment does not override it.
pub const DEFAULT_AUDIT_DIR: &str = "/var/log/lazypod/audit";

/// Fallback audit directory used when the default is not writable.
pub const FALLBACK_AUDIT_DIR: &str = "data/audit";

/// Fully resolved audit pipeline configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditConfig {
    /// Directory holding `audit.jsonl` and rotation siblings.
    pub dir: PathBuf,
    /// Batched flush policy: sync every N records or on an interval.
    pub fsync_batch: u32,
    /// Force the sink to fail (test injection only).
    pub inject_failure: bool,
    /// True when the directory came from the explicit environment.
    pub explicitly_configured: bool,
}

impl AuditConfig {
    /// Resolve audit configuration from the environment.
    ///
    /// Falls back to `data/audit` with a loud warning when neither the
    /// environment nor the system default is writable.
    #[must_use]
    pub fn from_env() -> Self {
        let raw_dir = std::env::var(ENV_AUDIT_DIR).ok().filter(|v| !v.is_empty());
        let explicitly_configured = raw_dir.is_some();
        let candidate =
            raw_dir.map_or_else(|| PathBuf::from(DEFAULT_AUDIT_DIR), |d| PathBuf::from(&d));

        if writable_dir(&candidate) {
            return Self::resolve(candidate, explicitly_configured);
        }

        if explicitly_configured {
            // The operator asked for this path; do not silently move it.
            tracing::error!(
                dir = %candidate.display(),
                "configured audit directory is unwritable; refusing to relocate an \
                 explicitly configured sink"
            );
            return Self::resolve(candidate, true);
        }

        tracing::warn!(
            default = DEFAULT_AUDIT_DIR,
            fallback = FALLBACK_AUDIT_DIR,
            "default audit directory unavailable; degrading to relative fallback"
        );
        Self::resolve(PathBuf::from(FALLBACK_AUDIT_DIR), false)
    }

    fn resolve(dir: PathBuf, explicitly_configured: bool) -> Self {
        let fsync_batch = match std::env::var(ENV_AUDIT_FSYNC).as_deref() {
            Ok("always") => 1,
            _ => 32,
        };
        let inject_failure = std::env::var(ENV_AUDIT_SINK).as_deref() == Ok("fail");
        Self {
            dir,
            fsync_batch,
            inject_failure,
            explicitly_configured,
        }
    }

    /// Enforce path hardening before any file is opened.
    ///
    /// Rejects world-writable directories or files and symlinked paths:
    /// either would let a local attacker tamper with the audit trail.
    ///
    /// # Errors
    /// Returns a description of every violated check.
    pub fn validate_hardening(&self) -> Result<()> {
        let dir = &self.dir;
        if dir.is_symlink() {
            anyhow::bail!("audit dir {} is a symlink", dir.display());
        }
        if !dir.is_absolute() && self.explicitly_configured {
            anyhow::bail!("audit dir {} must be absolute", dir.display());
        }
        verify_no_world_writable(dir)?;
        let ledger = dir.join("audit.jsonl");
        if ledger.exists() {
            if ledger.is_symlink() {
                anyhow::bail!("audit ledger {} is a symlink", ledger.display());
            }
            verify_no_world_writable(&ledger)?;
        }
        Ok(())
    }
}

fn verify_no_world_writable(path: &Path) -> Result<()> {
    let meta =
        fs::symlink_metadata(path).with_context(|| format!("inspecting {}", path.display()))?;
    let mode = meta.permissions().mode();
    if mode & 0o002 != 0 {
        anyhow::bail!("{} is world-writable (mode {:o})", path.display(), mode);
    }
    Ok(())
}

fn writable_dir(path: &Path) -> bool {
    let probe = path.join(".lazypod-audit-probe");
    match fs::create_dir_all(path)
        .and_then(|()| fs::write(&probe, b""))
        .and_then(|()| fs::remove_file(&probe))
    {
        Ok(()) => true,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rejects_world_writable_directory() {
        let base = std::env::temp_dir().join(format!(
            "lazypod-audit-test-{}",
            uuid::Uuid::now_v7().simple()
        ));
        std::fs::create_dir_all(&base).expect("create test dir");
        std::fs::set_permissions(&base, fs::Permissions::from_mode(0o777))
            .expect("set permissions");

        let cfg = AuditConfig {
            dir: base.clone(),
            fsync_batch: 32,
            inject_failure: false,
            explicitly_configured: false,
        };
        assert!(cfg.validate_hardening().is_err());

        std::fs::set_permissions(&base, fs::Permissions::from_mode(0o750))
            .expect("restore permissions");
        std::fs::remove_dir_all(&base).expect("cleanup");
    }

    #[test]
    fn test_accepts_hardened_directory() {
        let base = std::env::temp_dir().join(format!(
            "lazypod-audit-ok-{}",
            uuid::Uuid::now_v7().simple()
        ));
        std::fs::create_dir_all(&base).expect("create test dir");
        std::fs::set_permissions(&base, fs::Permissions::from_mode(0o750))
            .expect("set permissions");

        let cfg = AuditConfig {
            dir: base.clone(),
            fsync_batch: 32,
            inject_failure: false,
            explicitly_configured: false,
        };
        assert!(cfg.validate_hardening().is_ok());

        std::fs::remove_dir_all(&base).expect("cleanup");
    }

    #[test]
    fn test_rejects_symlinked_ledger() {
        let base = std::env::temp_dir().join(format!(
            "lazypod-audit-link-{}",
            uuid::Uuid::now_v7().simple()
        ));
        std::fs::create_dir_all(&base).expect("create test dir");
        let target = base.join("real.jsonl");
        std::fs::write(&target, b"{}\n").expect("seed target");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, base.join("audit.jsonl")).expect("symlink");

        let cfg = AuditConfig {
            dir: base.clone(),
            fsync_batch: 32,
            inject_failure: false,
            explicitly_configured: false,
        };
        #[cfg(unix)]
        assert!(cfg.validate_hardening().is_err());

        std::fs::remove_dir_all(&base).expect("cleanup");
    }
}
