# ADR-0008: Authentication Rate Limiting via In-Process Lockout Instead of slowapi

- **Status**: ACCEPTED (constitution deviation)
- **Date**: 2026-08-25
- **Deciders**: Lead Architect, Maintainers

## Context

The constitution baseline mandates slowapi for REST rate limiting and
Strawberry depth/complexity limiters for GraphQL. Both are Python-ecosystem
tools: slowapi binds to Starlette/FastAPI, which this project does not use, and
GraphQL was already rejected at the contract layer (ADR-0003). The server is a
Rust/axum binary where the concrete threat is not generic request volume but
credential attack against bearer tokens (ADR-0006): every verification pays an
Argon2id cost of m=64MiB, t=3, p=4, so unbounded failure loops are both a
brute-force vector and a memory/CPU amplifier.

The constitution's Architectural Flexibility clause permits alternative stack
components when domain requirements dictate, provided a formal ADR documents
problem context, an evaluated alternatives matrix across latency, throughput,
developer ergonomics, operational complexity, and ecosystem maturity, the
operational footprint, licensing audit, and migration strategy. This record
discharges that obligation for the protection scope.

## Evaluated Alternatives Matrix

| Criterion | tower-governor (governor middleware) | Custom in-process lockout (chosen) |
| --- | --- | --- |
| Latency | Per-request key extraction and GCRA cell check on the hot path, paid even by well-behaved clients | Zero overhead for clean peers; lockout state is one mutex-guarded map lookup ahead of Argon2id, and locked peers skip Argon2id entirely |
| Throughput | Generic route budgets cap legitimate traffic alongside attackers | Failure-scoped by design: only peers with recent failures occupy tracker entries; success clears the window |
| Developer ergonomics | Layer-style integration fits axum, but its model targets per-route request budgets rather than auth-failure semantics | Small single-purpose module (`crates/lazypod-server/src/ratelimit.rs`) whose semantics read directly from the auth threat model; unit plus integration coverage in `tests/ratelimit.rs` |
| Operational complexity | Adds governor, dashmap, and transitive dependencies to audit and pin, while its state would still be in-process anyway | std + tokio only; lockout tables are deliberately in-process so a restart clears them, with every transition mirrored to the audit ledger (ADR-0005) |
| Ecosystem maturity | governor is mature, but tower-governor is a thin binding that historically lags axum API movement | No external maturity dependency; behavior pinned by tests rather than upstream releases |

## Decision

Adopt an authentication-failure-scoped lockout implemented in-workspace:
per-peer (client IP) failure tracking with a default threshold of 5 failures
inside a 15-minute window, exponential lockouts starting at 60 seconds and
doubling per repeat offense up to a hard cap of 900 seconds. Lockout engages
before credential verification runs: locked peers receive a `401` problem
document carrying code `locked` (ADR-0009) without any Argon2id work.
Concurrent memory-hard verifications are additionally bounded by a tokio
semaphore (default 8 permits), with verification dispatched to the blocking
pool so bursts cannot stall the async runtime. Thresholds are tunable via
`LAZYPOD_RATELIMIT_AUTH_FAILURES` and `LAZYPOD_RATELIMIT_LOCKOUT_BASE_SECS`.
General per-route request budgets are explicitly deferred until an observed
abuse case justifies them; this deviation covers the authentication scope only
and does not claim GraphQL conformance (no GraphQL surface exists).

## Operational & Observability Footprint

Metrics emitted on the loopback :9108 listener:
`lazypod_auth_failures_total{reason="bad_token"|"locked"}`, feeding the
AuthFailureBurst alert rule. Every lockout engagement and lift is mirrored into
the hash-chained audit ledger as `LockoutApplied` / `LockoutLifted`, and locked
peers produce tracing warnings carrying the remaining lockout seconds.
Deployment tuning flows through the two environment variables above; restarts
clear lockout state by design because tables are in-process.

## Licensing & Supply Chain Audit

Workspace-internal implementation over std and tokio: no new third-party crates
introduced, so supply-chain impact is N/A beyond the existing inventoried set.
For completeness, the rejected alternative would have added tower-governor and
its governor core (Apache-2.0 OR MIT, OSI-compliant): rejection was on fit and
complexity grounds, not licensing.

## Migration Strategy

Expand-Contract N/A: no persisted state is replaced (lockout tables are
ephemeral and in-process). If general per-route budgets land later, they will
be introduced as a separate additive tower middleware layer governed by their
own ADR, not as a rewrite of this component.

## Related

- [adr-0006-paired-token-authn.md](adr-0006-paired-token-authn.md)
- [adr-0009-error-format-problem-details.md](adr-0009-error-format-problem-details.md) (envelope of the `locked` rejection)
- [adr-0005-read-only-default-posture.md](adr-0005-read-only-default-posture.md) (audit ledger receiving lockout transitions)
