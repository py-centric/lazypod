# ADR-0005: Read-Only Default Posture with Compile-Time Actions Gate

- **Status**: ACCEPTED
- **Date**: 2026-08-24
- **Deciders**: Lead Architect, Maintainers, CTO

## Context

lazypod controls containers on developer hosts; an accidental writable daemon is
a large blast radius for an internal tool. The verified design: the compile-time
Cargo feature `actions` is default-OFF and gates stop/start routes; without it,
the routes do not exist at all (read-only by route-absence, not by runtime
denial). Exec is permanently excluded. Audit is a local hash-chained JSONL log
plus journald ops logs; mutations fail closed when the audit sink is unwritable.
Off-host shipping stays deferred via TODO, with three documented candidates:
journald-FSS, tailer-forwarding, syslog.

## Decision

Keep route-absence as the read-only mechanism: default builds contain zero
mutating handlers; stop/start compile in only under `--features actions`; there
is no exec route in any configuration, ever. Every mutation appends to the
hash-chain before executing; on append failure it is rejected (fail-closed).
Off-host export remains an explicit TODO: evaluate journald-FSS, tailer-forwarding, and syslog in a future ADR before selecting one.

## Consequences

- Positive: per-binary posture is statically provable by inspecting the router;
  tamper-evident local trail; fail-closed prevents unaudited mutations.
- Negative: enabling lifecycle actions requires rebuilding/deploying an actions
  build; the audit chain is host-local until the off-host TODO lands, so a host
  attacker can truncate history.

## Alternatives Considered

| Option | Reason Rejected |
| --- | --- |
| Runtime authorization middleware (allow-by-default plus policy filter) | A misconfiguration silently yields a writable daemon; route-absence is provable from the router, middleware correctness is not observable after deploy. |
| Ship two binaries: readonly and full | Doubles the release matrix and invites configuration drift between artifacts; the Cargo feature achieves identical separation from one artifact and one channel. |
| Exec behind additional hardening flags | Rejected permanently: exec equals shell access on rootful engines regardless of controls; outside product scope by definition. |

## Operational & Observability Footprint

Mutating routes fail closed with `503 audit_unavailable` when the sink is
unwritable: storage degradation is, by design, visible downtime for mutations.
Operations owns `/var/log/lazypod` (the only writable path under systemd
`ProtectSystem=strict`), daily logrotate with 90 compressed rotations, and the
weekly `audit-verify` chain check; off-host shipping remains an open TODO.

## Licensing & Supply Chain Audit

Dependencies introduced: sha2 (Apache-2.0 OR MIT) for hash chaining; JSONL
serialization and timestamps use serde_json and chrono already in-tree. OSI
status: permissive.

## Migration Strategy

Expand-Contract N/A for data: the audit chain appends monotonically from record
zero. A deployment migration applies instead: enabling stop/start requires
rebuilding and redeploying an `--features actions` artifact on its own cycle.

## Related

- [adr-0002-purpose-built-axum-bridge.md](adr-0002-purpose-built-axum-bridge.md)
- [adr-0006-paired-token-authn.md](adr-0006-paired-token-authn.md)
