# ADR-0001: Split Single-Crate TUI into a Workspace (core, tui, server)

- **Status**: ACCEPTED
- **Date**: 2026-08-24
- **Deciders**: Lead Architect, Maintainers

## Context

lazypod is today one Rust crate: a ratatui/tokio TUI. Domain logic, the
`EngineClient` async-trait seam (`src/podman/mod.rs`, with the `LocalEngines`
CLI-subprocess implementation and the `MockEngine` test double), and the serde
models that normalize Docker/Podman JSON dialects all live in that single
compilation unit. The roadmap adds `crates/server` (REST/WebSocket bridge) and
`apps/mobile` (Flutter, Android-only internal tool) consuming the same domain
operations. Without a split, the server must either link TUI rendering code or
fork copies of the engine seam.

## Decision

Adopt a Cargo workspace: `crates/core` owns domain types, the dialect-normalizing
serde models, and the `EngineClient` trait; `crates/tui` owns ratatui/tokio
presentation; `crates/server` owns the axum bridge (ADR-0002). `apps/mobile`
talks only to the server API over HTTP/WS and never links core. Release channels
`tui-v*` and `server-v*` tag crates independently.

## Consequences

- Positive: independent builds and releases per channel; core is reused by the
  server without duplication; `MockEngine` travels with the trait, keeping
  server tests hermetic.
- Negative: one-off migration churn (path/import rewrites across the crate);
  larger CI matrix; workspace-wide lockstep for shared dependency bumps.

## Alternatives Considered

| Option | Reason Rejected |
| --- | --- |
| Keep the single crate; gate targets behind Cargo features | Feature-matrix combinatorics; the server binary would still link TUI/render dependencies; no independent versioning or release cadence. |
| Fork duplicated logic into separate repositories | Immediate drift of the EngineClient seam and serde normalizers; atomic cross-cutting changes become cross-repo PRs. |
| Extract only types into a shared lib, keep logic duplicated | Normalization rules (Docker vs Podman dialects) would diverge between TUI and server, reintroducing the exact bug class the serde models exist to kill. |

## Operational & Observability Footprint

No runtime surface of its own: the split is compile-time only, so binaries,
ports, and metric endpoints are unchanged. The operational gain is independent
builds and releases per channel (`tui-v*`, `server-v*`) at the cost of a wider
CI matrix. Observability behavior (tracing to journald, audit JSONL) travels
with its owning crates, not with the workspace layout.

## Licensing & Supply Chain Audit

Dependencies introduced: none (pure restructuring); the generated inventory
(`docs/generated/dependency-licenses.md`) carries over unchanged and remains
entirely permissive (MIT / Apache-2.0 / BSD-3-Clause). Project license stays
AGPL-3.0-only OR LicenseRef-Commercial.

## Migration Strategy

Expand-Contract N/A: no persisted state or wire contract changed. The split was
a mechanical module move (path/import rewrites) completed atomically at the
workspace cutover and verified by the existing test suite.

## Related

- [adr-0002-purpose-built-axum-bridge.md](adr-0002-purpose-built-axum-bridge.md)
- `src/podman/mod.rs` (EngineClient trait, LocalEngines, MockEngine)
