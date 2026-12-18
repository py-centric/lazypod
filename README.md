# Lazypod

[![License: AGPL-3.0-only OR LicenseRef-PyCentric-Commercial](https://img.shields.io/badge/License-AGPL--3.0--only%20OR%20LicenseRef--PyCentric--Commercial-blue.svg)](LICENSE)
[![Rust Quality](https://github.com/py-centric/lazypod/actions/workflows/quality.yml/badge.svg)](https://github.com/py-centric/lazypod/actions/workflows/quality.yml)

Lazypod is a modern, responsive Terminal User Interface (TUI) for container management, supporting both **Docker** and **Podman**. Inspired by the interface of [lazydocker](https://github.com/jesseduffield/lazydocker) and the [lazypodman](https://github.com/guillheu/lazypodman) project (which has unfortunately gone stale), it's written in Rust using `ratatui` and `crossterm`.

## Features
- Complete interactive TUI for Docker and Podman via `std::process::Command` integrations
- Multi-engine support: toggle between viewing Docker containers, Podman pods, or both
- View, start, stop, and remove running and stopped containers
- View images, pull from registry via interactive search, and spawn containers from images
- Direct Image Pulling and interactive configuration of Podman search registries
- Run Container popup with support for passing environment variables
- View volumes and networks
- Direct interactive shell dropping into running containers (`/bin/sh` or custom command)
- Embedded real-time log viewer for pods
- Contextual Help Bar depending on active tab and global Help Tooltips for keybindings

## Prerequisites
- **Podman**: Required for core functionality and Podman-specific features.
- **Docker** (Optional): Supported for viewing and managing Docker resources.
- **Rust/Cargo**: Required to build the project from source (`cargo version >= 1.75` recommended).

## Installation & Build

### Build from Source
To build the optimized release binary, ensure you have [Rust and Cargo](https://rustup.rs/) installed:

```bash
cargo build --release
```

The resulting binary will be located at `target/release/lazypod`.

### Execution
You can run the binary directly:
- **Linux/macOS**: `./target/release/lazypod`
- **Windows**: `.\target\release\lazypod.exe`

### Cross-Compilation (Optional)
Lazypod is built with `ratatui` and `crossterm`, making it cross-platform. To build for other architectures:
- **Windows**: `cargo build --release --target x86_64-pc-windows-msvc`
- **macOS (Intel)**: `cargo build --release --target x86_64-apple-darwin`
- **macOS (Apple Silicon)**: `cargo build --release --target aarch64-apple-darwin`

## Usage
Simply run:
```bash
cargo run
```
or use the optimized binary as shown above.

## Architecture

Lazypod is a Cargo workspace with four components sharing one domain layer:

- **`lazypod` TUI** (root package, `src/`) - ratatui/crossterm dashboard driving Docker/Podman through `lazypod-core`.
- **`crates/lazypod-core`** - shared domain models and engine abstraction (`std::process::Command` integrations).
- **`crates/lazypod-server`** - headless axum REST server exposing `/api/v1` on `127.0.0.1:8080`, read-only by default (mutating actions behind the `actions` cargo feature), with a hash-chained audit ledger and Prometheus metrics on `127.0.0.1:9108`.
- **`crates/lazypod-desktop`** - GPUI desktop client consuming the server API.

Deployment assets (Quadlet, systemd, Prometheus scrape/alerts on port 9090, logrotate, backup/restore scripts) live in `deploy/`. See [docs/architecture.md](docs/architecture.md) for diagrams, port mappings, and the full component breakdown.

## Remote Monitoring (Server + Android Client)

The repository ships three components:

| Component | Path | Description |
| --- | --- | --- |
| Terminal UI | `src/` | Original ratatui dashboard for local Docker/Podman |
| Server | `crates/lazypod-server` | Read-only REST API (`/api/v1`), hash-chained audit ledger, optional stop/start behind the `actions` cargo feature |
| Desktop UI | `crates/lazypod-desktop` | GPU-accelerated GPUI desktop client with resource monitor, inspector, and dependency graph |

Quick start for the monitoring stack lives in
[docs/project/MIGRATION_PLAN.md](docs/project/MIGRATION_PLAN.md); the security
model is documented in [docs/security.rst](docs/security.rst).

## Contributing

We welcome contributions! Please see our [CONTRIBUTING.md](CONTRIBUTING.md) guide for information on local development, testing, and our required branching strategy for automated Semantic Versioning.

All contributors must sign the [Contributor License Agreement](.github/CLA.md).

## License

Lazypod is dual-licensed: `AGPL-3.0-only OR LicenseRef-PyCentric-Commercial`.

- Open-source use is governed by the GNU Affero General Public License v3.0 only (AGPL-3.0-only).
- Commercial licensing is available from PyCentric under `LicenseRef-PyCentric-Commercial` for use cases incompatible with the AGPL.

See [LICENSE](LICENSE) for the full terms.
