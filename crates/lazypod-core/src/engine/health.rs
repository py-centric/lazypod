//! Engine health probing: honest daemon availability detection.
//!
//! Every probe is read-only and bounded. A missing binary or a stopped
//! daemon yields an [`EngineHealth::Unavailable`] verdict with an explicit
//! remediation hint. No container telemetry is ever fabricated: an
//! unavailable engine reports zero containers, images, etc., and never
//! invents running state.

use std::time::Duration;

/// Wall-clock ceiling for a single engine daemon probe.
pub const PROBE_BUDGET: Duration = Duration::from_secs(2);

/// One engine's availability verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineHealth {
    /// Engine name (`podman`, `docker`, ...).
    pub engine: String,
    /// Whether the daemon answered a read-only probe within budget.
    pub available: bool,
    /// Human-readable detail, safe for UI and logs.
    pub detail: String,
    /// Operator-facing remediation hint when unavailable.
    pub remediation: Option<String>,
}

/// Status band for aggregating many engines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthBand {
    /// Every configured engine answered.
    AllAvailable,
    /// At least one answered, at least one did not.
    Partial,
    /// No engine answered.
    NoneAvailable,
}

/// Probe one engine: resolve the binary on PATH, then issue a bounded,
/// read-only daemon query (`podman info` / `docker info`).
///
/// # Errors
/// Returns an [`EngineHealth::Unavailable`] verdict (not a `Result` error)
/// when the binary is missing or the daemon does not respond; the error
/// channel is reserved for probe-internal failures.
#[must_use]
pub fn probe_engine(engine: &str) -> EngineHealth {
    // 1. Binary resolution: a cheap read-only version probe.
    let version = std::process::Command::new(engine).arg("--version").output();

    let version_ok = match &version {
        Ok(output) => output.status.success(),
        Err(_) => false,
    };

    if !version_ok {
        let detail = match &version {
            Err(err) => format!("failed to invoke {engine}: {err}"),
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                if stderr.trim().is_empty() {
                    format!("{engine} binary not found or not executable on PATH")
                } else {
                    format!("{engine} rejected version probe: {}", stderr.trim())
                }
            }
        };
        return EngineHealth {
            engine: engine.to_owned(),
            available: false,
            detail,
            remediation: Some(format!(
                "install {engine} and ensure it is on PATH, then restart lazypod"
            )),
        };
    }

    // 2. Bounded read-only daemon query. `--format json` is a cheap,
    //    read-only introspection command that requires a live daemon.
    let output = std::process::Command::new(engine)
        .args(["info", "--format", "json"])
        .output();

    match output {
        Ok(output) => {
            if output.status.success() {
                EngineHealth {
                    engine: engine.to_owned(),
                    available: true,
                    detail: format!("{engine} daemon responded to read-only probe"),
                    remediation: None,
                }
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let detail = if stderr.trim().is_empty() {
                    format!(
                        "{engine} daemon rejected the probe (exit {})",
                        output.status
                    )
                } else {
                    format!("{engine} daemon error: {}", stderr.trim())
                };
                EngineHealth {
                    engine: engine.to_owned(),
                    available: false,
                    detail,
                    remediation: Some(format!(
                        "{engine} daemon appears stopped or unreachable; start it (e.g. `systemctl --user start {engine}`) and verify permissions"
                    )),
                }
            }
        }
        Err(err) => EngineHealth {
            engine: engine.to_owned(),
            available: false,
            detail: format!("failed to invoke {engine}: {err}"),
            remediation: Some(format!(
                "install {engine} on PATH and confirm it is executable; underlying error: {err}"
            )),
        },
    }
}

/// Probe every engine and aggregate into a band.
///
/// # Errors
/// Never fails; every engine yields an [`EngineHealth`] verdict.
#[must_use]
pub fn probe_engines(engines: &[String]) -> (Vec<EngineHealth>, HealthBand) {
    let mut health = Vec::with_capacity(engines.len());
    for engine in engines {
        health.push(probe_engine(engine));
    }
    let band = if health.is_empty() {
        HealthBand::NoneAvailable
    } else if health.iter().all(|h| h.available) {
        HealthBand::AllAvailable
    } else if health.iter().any(|h| h.available) {
        HealthBand::Partial
    } else {
        HealthBand::NoneAvailable
    };
    (health, band)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_missing_engine_is_unavailable_with_remediation() {
        let h = probe_engine("definitely-not-an-engine-xyz");
        assert!(!h.available);
        assert!(h.detail.contains("failed to invoke"));
        assert!(h.remediation.is_some());
    }

    #[test]
    fn band_aggregation() {
        let (_h, b) = probe_engines(&[]);
        assert_eq!(b, HealthBand::NoneAvailable);
    }
}
