# Architecture Decision Records

Index of ADRs for lazypod. New records follow MADR-lite structure and live in
this directory.

| Number | Title | Status | Date |
| --- | --- | --- | --- |
| [ADR-0001](adr-0001-workspace-split.md) | Split Single-Crate TUI into a Workspace (core, tui, server) | ACCEPTED | 2026-08-24 |
| [ADR-0002](adr-0002-purpose-built-axum-bridge.md) | Purpose-Built Axum Bridge Instead of Raw Engine API Exposure | ACCEPTED | 2026-08-24 |
| [ADR-0003](adr-0003-openapi-rest-contract.md) | Versioned OpenAPI REST Contract at /api/v1 | ACCEPTED | 2026-08-24 |
| [ADR-0004](adr-0004-websocket-event-streaming.md) | Single WebSocket Stream with Drop-Oldest Backpressure and Resync | ACCEPTED | 2026-08-24 |
| [ADR-0005](adr-0005-read-only-default-posture.md) | Read-Only Default Posture with Compile-Time Actions Gate | ACCEPTED | 2026-08-24 |
| [ADR-0006](adr-0006-paired-token-authn.md) | Paired Bearer Tokens as Mandatory Authentication | ACCEPTED | 2026-08-24 |
| [ADR-0007](adr-0007-rootless-podman-apiengines.md) | Rootless Podman via API-Backed Engines | NOT WRITTEN (outline) | 2026-08-24 |
| [ADR-0008](adr-0008-rate-limiting-lockout.md) | Authentication Rate Limiting via In-Process Lockout Instead of slowapi | ACCEPTED (deviation) | 2026-08-25 |
| [ADR-0009](adr-0009-error-format-problem-details.md) | RFC 7807 Problem Details as the REST Error Envelope | ACCEPTED | 2026-08-25 |
