# ADR-0004: Single WebSocket Stream with Drop-Oldest Backpressure and Resync

- **Status**: ACCEPTED
- **Date**: 2026-08-24
- **Deciders**: Lead Architect, Maintainers

## Context

The TUI and the mobile client need near-live container state. The server design
commits to exactly one WebSocket stream carrying typed events over a bounded
broadcast with drop-oldest behavior under backpressure, plus explicit Resync
frames for reconciliation. Polling and per-view connections do not scale to the
fleet views both clients render.

## Decision

Operate a single multiplexed WS endpoint. All event classes share one bounded
tokio broadcast; when a slow consumer fills its buffer, the oldest queued frames
are dropped (drop-oldest), never blocking publishers or other subscribers. Any
gap, detected or announced, is healed by Resync frames carrying full relevant
state. Clients must treat Resync as authoritative reconciliation and re-render.

## Consequences

- Positive: constant connection count per client; memory bounded by construction;
  simple crash-recovery story (reconnect, then Resync).
- Negative: subscribers may silently miss bursts between resyncs (accepted because
  state converges via Resync); stateful connections resist naive horizontal
  scaling; idle-timeout and ping tuning become operational concerns.

## Alternatives Considered

| Option | Reason Rejected |
| --- | --- |
| REST polling on an interval | Latency trades directly against request volume; idle fleets burn requests; measurable battery/network cost on Android; no push for state transitions. |
| SSE (text/event-stream) | Unidirectional: no client-initiated Resync request or subscribe control frames; per-event-class streams multiply connections against the HTTP/1.1 six-per-host cap. |
| MQTT via a broker (mosquitto or similar) | Adds always-on broker infrastructure and a second authentication system to a single-node internal tool; QoS machinery exceeds what one in-process tokio broadcast provides. |

## Operational & Observability Footprint

One stateful stream per client: memory is bounded by construction (drop-oldest
broadcast), but stateful connections resist naive horizontal scaling and
reinforce the single-node posture. Idle-timeout and ping tuning are operational
knobs; gap healing depends on clients honoring Resync frames, so resync volume
under burst loss is the watch item in journald ops logs.

## Licensing & Supply Chain Audit

Dependencies introduced: none beyond axum's built-in WebSocket upgrade (axum,
MIT). OSI status: unchanged, permissive.

## Migration Strategy

Expand-Contract N/A: new transport replacing polling designs that never
shipped. Frame types evolve additively under the ADR-0003 contract rules.

## Related

- [adr-0002-purpose-built-axum-bridge.md](adr-0002-purpose-built-axum-bridge.md)
- [adr-0003-openapi-rest-contract.md](adr-0003-openapi-rest-contract.md)
