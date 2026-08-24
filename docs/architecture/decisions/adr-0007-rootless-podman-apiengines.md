# ADR-0007: Rootless Podman via API-Backed Engines

- **Status**: NOT WRITTEN (placeholder outline)
- **Date**: 2026-08-24
- **Deciders**: TBD

## Context

Placeholder record. Expected subject: moving engine access beyond the current
`LocalEngines` CLI-subprocess implementation toward Podman's API socket, with
rootless operation as the target posture. No decision has been made.

## Open Questions

- Transport choice: per-user rootless Podman UNIX socket versus continued CLI wrapping?
- Do the Docker/Podman dialect-normalizing serde models hold against the Podman-compatible
  REST dialect, and what happens to `MockEngine` parity?
- Does `crates/server` proxy the socket directly, and under which credential boundary?
- What are the systemd user-session and lingering requirements on headless hosts?
- How does this interact with read-only-by-route-absence posture and the `actions`
  feature gate (ADR-0005)?
- Impact on release channels (`tui-v*`, `server-v*`, `mobile-v*`)?

## Decision

Not yet written.

## Related

- [adr-0001-workspace-split.md](adr-0001-workspace-split.md)
- `src/podman/mod.rs` (EngineClient trait, LocalEngines)
