# ADR-0002: Purpose-Built Axum Bridge Instead of Raw Engine API Exposure

- **Status**: ACCEPTED
- **Date**: 2026-08-24
- **Deciders**: Lead Architect, Maintainers

## Context

The TUI reaches engines through `LocalEngines`, which shells out to podman/docker
CLIs behind the `EngineClient` async-trait seam. A mobile client cannot do this:
Android cannot spawn host processes. Exposing the native Docker/Podman HTTP APIs
directly would publish both raw JSON dialects and dangerous verbs (exec, build)
to the LAN, with no place to hang authentication or the read-only posture of
ADR-0005.

## Decision

Build a purpose-built axum HTTP bridge in `crates/server`. It implements the same
domain operations over `EngineClient`, exposing REST under `/api/v1` (ADR-0003)
and one WebSocket stream (ADR-0004). Engines stay behind the seam; Docker/Podman
dialects are normalized exactly once, server-side, by the existing serde models.
Authentication middleware (ADR-0006) attaches at this layer.

## Consequences

- Positive: one normalized contract downstream; single choke point for token auth,
  audit fail-closed hooks (ADR-0005), and metrics on loopback :9108 for the
  externally running Prometheus scrape.
- Negative: we own translation maintenance as engine CLIs/APIs evolve; axum server
  becomes a second long-running artifact on its own `server-v*` channel.

## Alternatives Considered

| Option | Reason Rejected |
| --- | --- |
| Reverse-proxy the Docker/Podman API socket directly | Leaks two provider JSON dialects to every client; exposes exec/build surface, defeating read-only-by-route-absence; no clean auth insertion point. |
| gRPC service (tonic) | Flutter/grpc-web friction; heavier toolchain than the committed OpenAPI path; loses curl-level debuggability for an internal ops tool; streaming duplicates what one WebSocket already provides. |
| Mobile shells out to podman CLI like the TUI does | Impossible by platform constraint: the Android sandbox cannot spawn host podman processes. |

## Operational & Observability Footprint

Adds a second long-running artifact: a hardened systemd unit with journald ops
logs fed by tower-http TraceLayer spans, plus the loopback-only Prometheus
listener on 127.0.0.1:9108 scraped by the pre-existing external instance. The
single choke point concentrates auth failures, audit fail-closed hooks, and
engine-latency telemetry; `deploy/prometheus/alerts.yml` keys off metrics
emitted here.

## Licensing & Supply Chain Audit

Dependencies introduced: axum 0.8 (MIT), tower 0.5 and tower-http 0.7 (MIT) on
top of the tokio stack (MIT). OSI status: permissive throughout; no copyleft
entered the server crate, while the project itself remains AGPL-3.0-only OR
LicenseRef-Commercial.

## Migration Strategy

Expand-Contract N/A: greenfield service that replaced no prior persistence or
wire contract; no client consumed the bridge before it existed.

## Related

- [adr-0003-openapi-rest-contract.md](adr-0003-openapi-rest-contract.md)
- [adr-0005-read-only-default-posture.md](adr-0005-read-only-default-posture.md)
- `src/podman/mod.rs` (EngineClient seam, LocalEngines)
