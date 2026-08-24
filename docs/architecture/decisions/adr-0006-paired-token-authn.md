# ADR-0006: Paired Bearer Tokens as Mandatory Authentication

- **Status**: ACCEPTED
- **Date**: 2026-08-24
- **Deciders**: Lead Architect, Maintainers, CTO

## Context

The server accepts LAN connections: the externally running Prometheus scrapes
metrics on loopback :9108, while the API serves the TUI and the Android Flutter
client. The chosen mechanism pairs a device at enrollment and then authenticates
bearer tokens per request. Verification hashes against Argon2id with m=64MiB,
t=3, p=4, compares credentials in constant time, and keeps an active-session
cache so the KDF cost is paid once per session rather than per request. mTLS
remains an optional deployment hardening, not a requirement of the contract.

## Decision

Paired bearer tokens are the single mandatory authentication mechanism for all
`/api/v1` routes and the WebSocket stream. Enrollment issues per-device paired
credentials; any device can be revoked individually, and revocation must purge
its session-cache entries. Deployments may terminate TLS or add mTLS in front,
but the application never assumes their presence.

## Consequences

- Positive: cheap constant-time request-path checks via the session cache;
  per-device grant and revoke; works over plain HTTP inside a trusted LAN while
  permitting optional TLS/mTLS upgrades without contract changes.
- Negative: bearer tokens are replayable if captured without TLS; revocation
  must reliably invalidate cached sessions or revoked tokens linger until expiry;
  Argon2id at m=64MiB bounds enrollment throughput.

## Alternatives Considered

| Option | Reason Rejected |
| --- | --- |
| Mandatory mTLS with per-device client certificates | Provisioning and rotation burden lands on internal users; Android client-cert installation is hostile; revocation requires PKI/CRL plumbing we do not operate. Kept as an optional hardening instead. |
| OIDC/OAuth2 through an external IdP | Adds an external dependency and network hop to a self-contained host tool; no IdP is guaranteed present; token introspection adds per-request latency or yet another cache to invalidate. |
| HTTP Basic with a shared password | No per-device identity and no targeted revocation (revoke means rotate the global secret); credentials are resent on every request; encourages one password shared across every enrolled device. |

## Operational & Observability Footprint

Argon2id (m=64MiB, t=3, p=4) makes enrollment KDF-bound; concurrent
verifications are bounded by a semaphore (default 8 permits) so bursts cannot
use the memory-hard hash as an amplifier. Auth outcomes emit
`lazypod_auth_failures_total{reason}` on the loopback listener and mirror
`LockoutApplied` / `LockoutLifted` transitions into the audit ledger.
Revocation must purge session-cache entries or revoked tokens linger until
expiry.

## Licensing & Supply Chain Audit

Dependencies introduced: argon2 0.5 (Apache-2.0 OR MIT), subtle 2.6
(BSD-3-Clause) for constant-time comparison, plus base64, uuid, and rand
(Apache-2.0 OR MIT) for token plumbing. OSI status: permissive.

## Migration Strategy

Expand-Contract N/A: no prior authentication scheme existed to migrate from;
devices bootstrap through enrollment, and revocation plus re-enrollment is the
standing rotation path.

## Related

- [adr-0005-read-only-default-posture.md](adr-0005-read-only-default-posture.md)
- [adr-0002-purpose-built-axum-bridge.md](adr-0002-purpose-built-axum-bridge.md)
