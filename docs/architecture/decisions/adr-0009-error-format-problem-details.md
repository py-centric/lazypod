# ADR-0009: RFC 7807 Problem Details as the REST Error Envelope

- **Status**: ACCEPTED
- **Date**: 2026-08-25
- **Deciders**: Lead Architect, Maintainers

## Context

The constitution mandates strict RFC 7807 (`application/problem+json`) formats
for REST error responses. Early server iterations answered failures with a
custom flat envelope: ad-hoc JSON bodies carrying `code` and `message` with no
standard media type, which forced every client to learn a private format and
defeated generic problem-details tooling. The Flutter client and any scripted
consumers need stable machine-readable error classes plus a correlation id that
ties a failure body to journald spans and audit ledger rows.

## Decision

Every REST failure renders as `application/problem+json` with the core members
`type`, `title`, `status`, `detail`. `type` is always `about:blank`: the HTTP
status code carries the authoritative semantics and no per-error-type URIs are
minted. Two extension members are added:

- `code`: stable machine-readable error class (`not_found`, `unauthorized`,
  `locked`, `missing_idempotency_key`, `upstream_timeout`, `engine_error`,
  `internal_error`) that clients branch on.
- `request_id`: correlation id echoed from a valid inbound `X-Request-ID` or
  minted as UUIDv7; it is also set on the response header, woven into journald
  spans, and written into audit records.

A deprecated `message` member mirrors `detail` purely as a compatibility shim
for clients built before this migration; new consumers MUST read `detail`.
Internal failure chains stay opaque in bodies (fixed copy such as "internal
server error") while full chains go to server-side logs only.

## Alternatives Considered

| Option | Reason Rejected / Deferred |
| --- | --- |
| Keep the custom `{code, message}` envelope | Rejected: violates the constitution baseline that REST errors strictly comply with RFC 7807; nonstandard bodies duplicate what the standard already specifies and break generic clients. |
| Full OTel-aligned error objects (embedded trace/span ids, exception semantics) | Deferred: trace correlation currently rides the validated `traceparent` echo plus `request_id`; richer OTel error mapping waits until OpenTelemetry SDK adoption lands so no speculative fields freeze into the contract early. |

## Operational & Observability Footprint

Failures log through the central error taxonomy with an `error.code` field at
severity matched to class (debug for client mistakes, warn for upstream and
lockout events, error for internal chains). `request_id` ties response bodies,
the `X-Request-ID` response header, journald request spans, and audit rows into
one correlation path. Integration tests assert the problem content type on
failure routes, keeping the envelope regression-proof.

## Licensing & Supply Chain Audit

Dependencies introduced: none. Serialization uses serde_json already in the
generated inventory (Apache-2.0 OR MIT); RFC 7807 compliance is a formatting
convention, not a library. Supply-chain impact N/A.

## Migration Strategy

Expand-Contract applied at the contract level: expand (problem envelope ships
with the legacy `message` alias mirroring `detail`), contract (openapi.yaml and
clients migrate to `detail` / `code`; `message` is marked deprecated), remove
(alias deletion across a `server-v*` channel cycle once no reader remains).
Wire compatibility holds throughout the window; dropping the alias earlier is a
contract violation under ADR-0003.

## Related

- [adr-0003-openapi-rest-contract.md](adr-0003-openapi-rest-contract.md) (additive-only evolution rules)
- [adr-0008-rate-limiting-lockout.md](adr-0008-rate-limiting-lockout.md) (`locked` problem response)
