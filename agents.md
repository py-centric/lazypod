# Lazypod Agent Governance (`agents.md`)

This repository follows the PyCentric Constitutional Engineering Standards (`pc init --ai`).

## 1. Architecture & Layering
- **Workspace Crates**:
  - `lazypod-core` (`crates/lazypod-core`): Engine-agnostic domain models, Podman/Docker CLI adapters, `/proc` host metrics, and async command orchestration. Must never depend on `ratatui`, `crossterm`, or `axum`.
  - `lazypod-server` (`crates/lazypod-server`): Axum HTTP/WebSocket control plane, bearer auth, Argon2id pairing, hash-chained audit logs, Prometheus `/metrics`, health probes, and OpenAPI 3.1 contract (`contracts/api/v1/openapi.yaml`).
  - `lazypod` (`src/`): Ratatui + Crossterm TUI binary consuming `lazypod-core`.
  - `lazypod-desktop` (`crates/lazypod-desktop`): GPU-accelerated GPUI desktop application consuming `lazypod-core` (Flutter UI in `apps/mobile` deprecated and removed).
- **Module Size Ceiling (`GL-01`)**: Keep source modules `<= 400` lines; split cohesive helpers into submodules.

## 2. Constitutional Invariants
- `[INV-TYPOGRAPHY]`: Zero Unicode em-dashes (`\u2014`) or en-dashes (`\u2013`) in code, comments, docs, or UI strings. Use ASCII hyphens `-` or colons `:`.
- `[INV-STDOUT-JSON]`: Server logs emit structured tracing output; TUI never writes raw `println!`/`eprintln!` to stdout while in alternate screen.
- **No Unchecked Panics**: Never use `.unwrap()` or `.expect()` in production code paths; propagate errors with `thiserror` / `anyhow`.
- **Zero-Drift OpenAPI 3.1**: Any new or modified `lazypod-server` route must be reflected in `contracts/api/v1/openapi.yaml`.

## 3. Mandatory Verification Gates
```bash
pc audit --json
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings -W clippy::pedantic
cargo test --workspace
cargo test -p lazypod-server --features actions
```
