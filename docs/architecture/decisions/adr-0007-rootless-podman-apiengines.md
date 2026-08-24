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

## Alternatives Considered

Preliminary dispositions from scoping; none are final until the decision record
is written.

| Option | Current Disposition |
| --- | --- |
| Per-user rootless Podman UNIX socket (`podman system service`) | Leading candidate: matches the rootless target posture; credential boundary and proxying model remain open questions above. |
| Retain CLI-subprocess wrapping (`LocalEngines`) | Incumbent fallback: proven and hermetic behind `EngineClient`, but spawn overhead and dialect-parsing fragility are what motivate the API evaluation. |
| Rootful Docker-compatible socket proxy | Rejected for now: conflicts with the rootless goal and widens the blast radius that ADR-0005 exists to contain. |

## Operational & Observability Footprint

Pending the decision. Expected items to resolve with it: systemd user-session
and lingering requirements on headless hosts, the credential boundary of the
socket (and whether `crates/server` proxies it directly), and keeping
`MockEngine` parity so server tests stay hermetic through any transport switch.

## Licensing & Supply Chain Audit

Expected N/A: engine access would move to Podman's own API/socket, introducing
no new third-party crates in the leading design. Any future client-side crate
will be audited into the generated license inventory before adoption.

## Migration Strategy

If adopted, Expand-Contract likely applies at the transport seam: run
CLI-backed and socket-backed `EngineClient` implementations in parallel behind
the trait, shift traffic per deployment, then retire `LocalEngines`. MockEngine
parity tests gate each phase.

## Related

- [adr-0001-workspace-split.md](adr-0001-workspace-split.md)
- `src/podman/mod.rs` (EngineClient trait, LocalEngines)
