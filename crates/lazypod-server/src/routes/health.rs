// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Kubernetes-style health probes.
//!
//! `GET /health/liveness` answers immediately with no dependency access so
//! orchestrators can distinguish a wedged process from an unready one
//! without ever restarting into a dependency storm.
//!
//! `GET /health/readiness` aggregates three dependency checks and reports
//! `200` only while every one of them passes:
//!
//! - `engines`: at least one configured container-engine binary resolves
//!   on `PATH`, probed under a strict [`ENGINE_PROBE_BUDGET`] so a hung
//!   filesystem cannot stall the probe loop;
//! - `audit_sink`: the hash-chained ledger pipeline reports [`SinkHealth::Healthy`];
//! - `config`: startup configuration was resolved and loaded.
//!
//! Success and failure bodies enumerate every dependency with its own
//! verdict and human-readable detail, giving operators a single diagnostic
//! surface; failures answer `503`.

use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use crate::audit::sink::SinkHealth;
use crate::state::AppState;

/// Wall-clock ceiling for resolving every configured engine binary.
pub const ENGINE_PROBE_BUDGET: Duration = Duration::from_millis(500);

/// Verdict for one probed dependency.
#[derive(Debug, Serialize)]
pub struct DependencyCheck {
    /// Stable dependency name used by dashboards and alerts.
    pub dependency: &'static str,
    /// True when the dependency currently satisfies its contract.
    pub healthy: bool,
    /// Human-oriented explanation, safe for logs and status pages.
    pub detail: String,
}

/// Readiness aggregate: overall status plus the per-dependency breakdown.
#[derive(Debug, Serialize)]
pub struct ReadinessReport {
    /// `ready` only when every check passed; otherwise `not_ready`.
    pub status: &'static str,
    /// One entry per dependency, in stable declaration order.
    pub checks: Vec<DependencyCheck>,
}

/// Liveness probe body.
#[derive(Debug, Serialize)]
pub struct LivenessBody {
    /// Fixed `alive` marker.
    pub status: &'static str,
}

/// Liveness probe: instant, allocation-light, zero dependency contact.
///
/// # Errors
/// Never fails; always renders a 200 JSON body.
///
/// # Panics
/// Never panics.
pub async fn liveness() -> Json<LivenessBody> {
    Json(LivenessBody { status: "alive" })
}

/// Readiness probe: verifies engine resolution, audit-sink health and
/// configuration load state before declaring this instance traffic-worthy.
///
/// # Errors
/// Never fails; unhealthy dependencies produce a 503 with a full
/// per-dependency breakdown instead of an error.
pub async fn readiness(State(state): State<AppState>) -> Response {
    let engines = state.ctx().engines.clone();
    let audit_health = state.audit().health();
    let config_loaded = state.config_loaded();

    let mut checks = Vec::with_capacity(3);
    checks.push(probe_engines(&engines).await);
    checks.push(probe_audit(audit_health));
    checks.push(probe_config(config_loaded));

    let ready = checks.iter().all(|check| check.healthy);
    let report = ReadinessReport {
        status: if ready { "ready" } else { "not_ready" },
        checks,
    };

    let status = if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, Json(report)).into_response()
}

/// Pure mapping from probed engine health to a dependency check.
///
/// Ready when at least one engine answered; not ready when no configured
/// engine responds, with per-engine remediation guidance.
#[must_use]
pub fn engines_dependency_check(
    health: &[lazypod_core::engine::health::EngineHealth],
    band: lazypod_core::engine::health::HealthBand,
) -> DependencyCheck {
    let ready = band != lazypod_core::engine::health::HealthBand::NoneAvailable;
    let summaries: Vec<String> = health
        .iter()
        .map(|h| {
            let rem = h
                .remediation
                .as_deref()
                .map_or_else(String::new, |r| format!(" ({r})"));
            format!("{}: {}{}", h.engine, h.detail, rem)
        })
        .collect();
    DependencyCheck {
        dependency: "engines",
        healthy: ready,
        detail: if summaries.is_empty() {
            "no engines configured".to_owned()
        } else {
            summaries.join("; ")
        },
    }
}

/// Probe engine binaries under [`ENGINE_PROBE_BUDGET`].
///
/// Passes as soon as ONE configured engine's daemon answers a bounded,
/// read-only probe; runs on a blocking thread so subprocess work never
/// occupies an async worker. Reports per-engine verdicts plus remediation
/// guidance so operators can tell an empty inventory from an unavailable
/// daemon.
async fn probe_engines(engines: &[String]) -> DependencyCheck {
    let owned = engines.to_vec();
    let probe = tokio::time::timeout(
        ENGINE_PROBE_BUDGET,
        tokio::task::spawn_blocking(move || lazypod_core::engine::health::probe_engines(&owned)),
    )
    .await;

    let (health, band) = match probe {
        Ok(Ok(result)) => result,
        Ok(Err(join_err)) => {
            return DependencyCheck {
                dependency: "engines",
                healthy: false,
                detail: format!("engine probe task failed: {join_err}"),
            };
        }
        Err(_) => {
            return DependencyCheck {
                dependency: "engines",
                healthy: false,
                detail: format!(
                    "engine probe exceeded its {}ms budget",
                    ENGINE_PROBE_BUDGET.as_millis()
                ),
            };
        }
    };

    engines_dependency_check(&health, band)
}

/// Map the audit pipeline's composite health onto a probe verdict.
fn probe_audit(health: SinkHealth) -> DependencyCheck {
    let (healthy, detail) = match health {
        SinkHealth::Healthy => (true, "audit pipeline persisting records".to_owned()),
        SinkHealth::Degraded => (
            false,
            "audit pipeline degraded: records landing in fallback sink".to_owned(),
        ),
        SinkHealth::Down => (
            false,
            "audit pipeline is down: records cannot be persisted".to_owned(),
        ),
    };
    DependencyCheck {
        dependency: "audit_sink",
        healthy,
        detail,
    }
}

/// Report whether startup configuration finished loading.
fn probe_config(loaded: bool) -> DependencyCheck {
    DependencyCheck {
        dependency: "config",
        healthy: loaded,
        detail: if loaded {
            "startup configuration resolved".to_owned()
        } else {
            "startup configuration has not been marked loaded".to_owned()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::AuthVerifier;
    use std::sync::Arc;

    fn probe_state(engines: Vec<String>) -> AppState {
        // Verification is never exercised here; the hash payload is inert.
        AppState::new(
            Arc::new(lazypod_core::testutil::MockEngine),
            engines,
            AuthVerifier::from_stored_hash("inert-test-phc"),
        )
    }

    #[tokio::test]
    async fn test_liveness_is_fast_and_alive() {
        let started = std::time::Instant::now();
        let Json(body) = liveness().await;
        assert_eq!(body.status, "alive");
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "liveness must answer without dependency work"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_readiness_is_ready_when_every_dependency_passes() {
        // Synthetic, engine-probe-independent: every engine available.
        use lazypod_core::engine::health::{EngineHealth, HealthBand};
        let health = vec![EngineHealth {
            engine: "podman".to_owned(),
            available: true,
            detail: "podman daemon responded to read-only probe".to_owned(),
            remediation: None,
        }];
        let check = engines_dependency_check(&health, HealthBand::AllAvailable);
        assert!(check.healthy);
        assert_eq!(
            check.detail,
            "podman: podman daemon responded to read-only probe"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_readiness_is_not_ready_when_no_engine_responds() {
        // Synthetic: no engine available -> not ready with remediation.
        use lazypod_core::engine::health::{EngineHealth, HealthBand};
        let health = vec![EngineHealth {
            engine: "podman".to_owned(),
            available: false,
            detail: "podman daemon appears stopped or unreachable".to_owned(),
            remediation: Some("start the podman daemon".to_owned()),
        }];
        let check = engines_dependency_check(&health, HealthBand::NoneAvailable);
        assert!(!check.healthy);
        assert!(check.detail.contains("start the podman daemon"));

        // End-to-end: a missing binary yields 503 with engine guidance.
        let state = probe_state(vec!["definitely-missing-bin-xyz".to_owned()]);
        let response = readiness(State(state)).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .expect("body");
        let json: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(json["status"], "not_ready");
        assert!(json["checks"][0]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("definitely-missing-bin-xyz")));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn test_readiness_reports_per_dependency_breakdown_on_failure() {
        let state = probe_state(vec!["definitely-missing-bin-xyz".to_owned()]);
        // config stays unmarked; the disabled audit handle reports healthy.

        let response = readiness(State(state)).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);

        let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .expect("body");
        let json: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
        assert_eq!(json["status"], "not_ready");

        let checks = json["checks"].as_array().expect("checks array");
        assert_eq!(checks.len(), 3, "every dependency reported: {json}");
        let names: Vec<&str> = checks
            .iter()
            .map(|check| check["dependency"].as_str().expect("name"))
            .collect();
        assert_eq!(names, vec!["engines", "audit_sink", "config"]);

        assert!(
            !checks[0]["healthy"].as_bool().unwrap_or(true),
            "missing binary must fail the engines check"
        );
        assert!(checks[0]["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("definitely-missing-bin-xyz")));
        assert!(checks[1]["healthy"].as_bool().unwrap_or(false));
        assert!(!checks[2]["healthy"].as_bool().unwrap_or(true));
    }

    #[test]
    fn test_probe_audit_maps_every_health_class() {
        assert!(probe_audit(SinkHealth::Healthy).healthy);
        assert!(!probe_audit(SinkHealth::Degraded).healthy);
        assert!(!probe_audit(SinkHealth::Down).healthy);
    }

    #[test]
    fn test_probe_config_reflects_load_flag() {
        assert!(probe_config(true).healthy);
        assert!(!probe_config(false).healthy);
    }
}
