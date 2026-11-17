# Changelog

All notable changes to Lazypod are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-11-18
### Added
- **Host & Pod/Container Resource Telemetry (`lazypod-core`, `lazypod-server`)**:
  - Linux `/proc` host metrics collector (aggregate & per-core CPU %, load averages, RAM/Swap, network Rx/Tx, root FS usage).
  - Concurrent Podman/Docker `stats --no-stream` collector with 25s timeout budget and pod-level aggregation (`PodStats`, `ContainerStats`, `ResourceStatsSnapshot`, `PodGroup`).
  - Bearer-gated `GET /api/v1/stats` endpoint and OpenAPI 3.1 contract entry.
- **Unified `btop`/`btm`-Style TUI & Obsidian Dark Theme (`lazypod`)**:
  - Full-screen resource monitor (`b` key) with CPU gauge, 60-sample sparkline, per-core CPU readouts, Memory/Swap gauges, Net/Storage summary, and hierarchical `Pod -> Container` table.
  - PyCentric Obsidian Dark palette (`Theme::current()`) with automatic `NO_COLOR=1` fallback across all panels, `Details`, and `Logs`.
  - Live container/pod resource usage in `Details` and colorized log severity/HTTP highlighting in `Logs`.
  - Clickable column-header sorting (`Pod / Container`, `Status`, `CPU %`, `Memory`, `Net Rx / Tx`, `Block R / W`, `PIDs`, `Volumes`) with reverse-sort toggle (`▼`/`▲`) and mouse scroll/collapse support.
  - Live `/` resource filtering across panels.
- **Governance, Ops & Security**:
  - Scaffolded `agents.md`, `design.md`, and `pc.toml`; added AlmaLinux rootless Podman Quadlet unit and container-aware DR backup/restore scripts.
  - Updated `Cargo.lock` to clear reachable security advisories; untracked `apps/mobile` from git.

### Changed
- Refactored 7 `> 400` LOC Rust modules into `<= 400` line submodules and resolved workspace `clippy -D warnings` lints.
- Server: WebSocket event stream at `/api/v1/events` (ADR-0004 MVP): authoritative snapshot frames on connect and on change, 20s pings, slow-consumer close 1013
- Server: opt-in rustls TLS termination (`LAZYPOD_TLS_CERT`/`LAZYPOD_TLS_KEY`), RFC 7807 problem+json errors, Idempotency-Key enforcement on mutations, liveness/readiness probes, SIGTERM drain, request-duration histogram, retry with full jitter on read-only engine commands (ADR-0010)
- Mobile: live dashboard/list updates over WebSocket with reconnect backoff and lifecycle-aware socket management; real log follow mode; adaptive navigation shell (bottom bar / rail / extended rail); offline banner with cached-data fallback; container-death notifications; PyCentric attribution

### Changed
- Server error responses migrated to `application/problem+json` (`message` field deprecated in favour of `detail`)


### Added

- server: RFC 7807 `application/problem+json` error envelope on all REST failure responses.
- server: mandatory `Idempotency-Key` enforcement on mutating endpoints to deduplicate client retries.
- server: liveness and readiness health probes with backing-service reachability checks.
- server: hash-chained JSONL audit ledger with an offline `audit-verify` CLI and fail-closed mutation semantics.
- server: Prometheus metrics listener plus structured tracing pipeline with secret redaction.
- mobile: Flutter Android client speaking the OpenAPI v1 contract.
- mobile: offline banner and stale-data resilience for cached screens.
- mobile: shared EmptyState widget with call-to-action slot.
- mobile: PyCentric branding attribution.
- ops: hardened systemd unit, logrotate profile, environment template, and Prometheus scrape configs for deployments.
- ops: weekly audit digest script and milestone tracker.
- ci: Android release pipeline (`release-mobile`) with optional keystore signing, plus an advisory coverage job.

### Changed

- server: auth attempts throttled per source IP; repeat offenders locked out with exponential backoff; every mutation audited end to end.
- server: graceful SIGTERM shutdown with W3C trace-context propagation across requests.
- core: engine access extracted into the headless `lazypod-core` crate exposing a typed `CoreEvent` stream.
- docs: dependency license inventory now generated from exact `Cargo.lock` pins via `task licenses:generate`.

### Fixed

- server: rejected-action audit records are awaited before the error response returns.
- server: credential-prose redaction gap surfaced by golden tests is closed.
- server: engine filters are allowlisted and peer addresses populated on audit events.
- mobile: zero-warning analyze gate restored; navigation, engine parameters, authenticated pairing, and alerts wired.
- tui: diagnostics rerouted away from the terminal screen; full repaint forced on resize and focus events.
