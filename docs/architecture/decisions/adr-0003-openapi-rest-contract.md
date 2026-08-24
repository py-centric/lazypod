# ADR-0003: Versioned OpenAPI REST Contract at /api/v1

- **Status**: ACCEPTED
- **Date**: 2026-08-24
- **Deciders**: Lead Architect, Maintainers

## Context

The server exposes REST under `/api/v1`; consumers are the Android Flutter app,
scripts, and future integrations. This is an internal tool with few users, but
mobile releases are decoupled from server releases through the `server-v*` and
`mobile-v*` versioning channels. That decoupling only works if compatibility is
machine-checkable rather than tribal knowledge.

## Decision

`contracts/api/v1/openapi.yaml` is the canonical contract for every REST route
under `/api/v1`. Evolution is strictly additive: new endpoints, new optional
fields, new methods. Renames, type changes, and deletions require deprecation
across at least one `server-v*` channel cycle and are contract violations until
then. Handlers are reviewed against the schema; the Flutter app generates typed
clients from it.

## Consequences

- Positive: generated typed clients for mobile; additive-only rule is mechanically
  checkable by diffing openapi.yaml; channel-based versioning maps cleanly onto
  contract versions.
- Negative: schema-first discipline adds upfront cost to every endpoint; handlers
  can diverge from the yaml if review lapses, so spec changes must ship with code.

## Alternatives Considered

| Option | Reason Rejected |
| --- | --- |
| GraphQL schema | Client-shaped queries buy nothing for a fixed ops dashboard; caching and N+1 complexity; a second query language to secure alongside route-absence posture. |
| Ad-hoc JSON endpoints documented in prose | Spec and handlers drift silently; no machine-readable basis for the additive-only rule; no codegen path for Flutter. |
| Protobuf IDL as the contract (instead of OpenAPI) | Weaker curl/browser ergonomics for an internal tool; duplicates the contract system already chosen in ADR-0002's protocol decision. |

## Operational & Observability Footprint

Contract discipline is an operational control: spec changes must ship with
handler code in the same change, and spec-vs-handler drift review is part of
the PR gate. Generated Flutter clients pin consumers to additive evolution, so
deprecations pace mobile rollout across one `server-v*` channel cycle.

## Licensing & Supply Chain Audit

Dependencies introduced: none in Rust; `contracts/api/v1/openapi.yaml` is data,
not a dependency. Flutter-side client codegen uses the app's existing toolchain.
OSI status: N/A (no third-party code introduced).

## Migration Strategy

Expand-Contract applied at the API level by policy: additions first (expand),
deprecation across at least one `server-v*` channel cycle (contract), removal
only after the cycle elapses. Breaking changes are contract violations until
their deprecation window completes.

## Related

- [adr-0002-purpose-built-axum-bridge.md](adr-0002-purpose-built-axum-bridge.md)
- [adr-0004-websocket-event-streaming.md](adr-0004-websocket-event-streaming.md)
