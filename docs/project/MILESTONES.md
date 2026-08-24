# Remote Monitoring Initiative - Milestones

Tracks the Flutter/remote initiative on branch `flutter`. Decisions live in
`docs/architecture/decisions/`; security posture in `docs/security.rst`;
ops runbooks in `docs/operations.rst`. Last updated: 2026-08-24.

Status: [x] done | [~] partial | [ ] open

## M1 - Rust Foundation

Exit criteria: workspace green, server serving authed read-only API,
audit ledger fail-closed and verifiable.

- [x] Workspace split: root TUI + `crates/lazypod-core` + `crates/lazypod-server`
- [x] Timeout budgets on all engine calls; typed `ResourceAction` verbs
- [x] `CoreEvent` extraction; headless commands; MockEngine promotion
- [x] Axum skeleton: `/healthz`, `/readyz`, `/version` + authed `/api/v1`
- [x] Argon2id bearer auth (m=64MiB t=3 p=4), constant-time verify
- [x] Request-id middleware + uniform error envelopes
- [x] Audit subsystem: hash-chained JSONL, fail-safe sink, fail-closed gate
- [x] Redaction layers (keys, value shapes, credential prose)
- [x] Metrics listener (loopback) for existing Prometheus
- [x] `audit-verify` CLI + CI feature matrix + deploy artifacts

## M2 - Contract + Flutter Alpha

Exit criteria: OpenAPI frozen v1; Android APK pairing, monitoring,
capability-gated stop/start working end to end.

- [x] OpenAPI 3.1 contract under `contracts/api/v1`
- [x] Flutter scaffold: Riverpod, go_router, secure token storage
- [~] Pairing flow (works over HTTP LAN; TLS/pinning pending)
- [x] Dashboard, container list/detail, log viewer screens
- [x] Action buttons gated on `/version.capabilities`
- [x] Wire navigation entry points (dashboard -> containers, logs route fix)
- [x] Thread `engine` param through client actions/logs/inspect calls
- [ ] WebSocket `/api/v1/events` server implementation (ADR-0004) - client
      repointed at REST polling + foreground alerts as the interim; stream
      remains the accepted end-state
- [x] Signed APK release workflow (`release-mobile.yml`, signing optional)
- [~] Container-death notification path: foreground local alerts shipped;
      background push relay (ntfy/UnifiedPush) still open

## M3 - Security Hardening

Exit criteria: beta blockers closed; controls documented = controls shipped.

- [x] Engine filter allowlist (arbitrary-execution path closed)
- [x] Peer-address attribution for audit records
- [x] Credential-prose redaction gap closed
- [x] Auth rate limiting + lockout (emits LockoutApplied/Lifted events)
- [x] Mutation audit emission (ActionAttempted/Accepted/Rejected wiring)
- [x] Authenticated pairing verification (not public `/version`)
- [x] Explicit network-security-config + http:// pairing warning
- [x] Token rotation subcommand (per-device tokens still open)
- [~] Coverage job added (advisory); >=90% gate on audit/redaction/
      ratelimit modules pending threshold tuning
- [ ] Beta drill: audit-outage simulation recorded in operations docs

## Risk register

| Risk | Trigger | Response |
| --- | --- | --- |
| Solo maintainer across 3 stacks | <4h/wk for 2 quarters | Freeze scope; handover docs sprint |
| Audit evidence host-local | Host compromise | Off-host shipping decision (TODO in ADR-0005) |
| Unthrottled Argon2id exposure | Server on routable interface | Rate limiter before any non-loopback bind |
| Client/server contract drift | WS shipped vs stub | Land ADR-0004 stream or repoint client at polling |

## Review cadence

Weekly digest via `scripts/weekly-digest.sh`; quarterly external
architecture review; milestone status updated in same PR as changes.
