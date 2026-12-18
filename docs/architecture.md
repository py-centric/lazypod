# lazypod Architecture

This document describes the architecture of **lazypod** v0.2.0, a PyCentric L0 foundations project providing a terminal and desktop UI for rootless Podman and Docker container management, plus a headless monitoring server. The repository is a Cargo workspace: the root package `lazypod` is the TUI binary, and the workspace members are `crates/lazypod-core`, `crates/lazypod-server`, and `crates/lazypod-desktop`.

## System Overview

lazypod is split into four Rust components that share one domain layer:

- **`lazypod` (root package, `src/`)** - the interactive TUI built on `ratatui` 0.30.2 and `crossterm` 0.28. It talks to Docker and Podman through `lazypod-core`, which shells out to the engine CLIs via `std::process::Command`.
- **`crates/lazypod-core`** - shared domain models (containers, images, pods, volumes, networks, ports parsing) and the engine abstraction used by both the TUI and the server. Ships a `test-util` feature for integration tests.
- **`crates/lazypod-server`** - headless REST server built on `axum` 0.8.9 (with WebSocket support) exposing `/api/v1`. The default build is strictly read-only; mutating stop/start endpoints are gated behind the opt-in `actions` cargo feature. It maintains a hash-chained audit ledger (`sha2`), uses `argon2` for credential hashing, `rustls`/`tokio-rustls` for TLS, `qrcode` for `lazypod://pair` pairing payloads, and `metrics-exporter-prometheus` for metrics.
- **`crates/lazypod-desktop`** - GPU-accelerated GPUI desktop client with resource monitor, inspector, and dependency graph, consuming the server API.

Verified network ports:

| Port | Bind (default) | Purpose | Configured by |
| --- | --- | --- | --- |
| 8080 | `127.0.0.1:8080` | lazypod-server REST API (`/api/v1`) and WebSocket | `LAZYPOD_LISTEN_ADDR` in `deploy/env/lazypod.env.example`; `DEFAULT_LISTEN_ADDR` in `crates/lazypod-server/src/config.rs` |
| 9108 | `127.0.0.1:9108` | Prometheus metrics exporter | `LAZYPOD_METRICS_ADDR`; `DEFAULT_METRICS_ADDR` in `crates/lazypod-server/src/metrics.rs`; `PublishPort=127.0.0.1:9108:9108` in `deploy/quadlets/lazypod-server.container` |
| 9090 | `127.0.0.1:9090` | Prometheus server UI (infra pod started via `Taskfile.yml`, `PROM_PORT`) | `Taskfile.yml`; scraped target config in `deploy/prometheus/scrape.yml` |

```mermaid
flowchart TD
    Operator["Operator terminal"] --> TUI["lazypod TUI (src/, ratatui + crossterm)"]
    Desktop["crates/lazypod-desktop (GPUI client)"] -->|"REST /api/v1 + WebSocket on :8080"| Server["crates/lazypod-server (axum)"]
    TUI --> Core["crates/lazypod-core (domain + engine)"]
    Server --> Core
    Core -->|"std::process::Command"| Podman["podman CLI"]
    Core -->|"std::process::Command"| Docker["docker CLI"]
    Server --> Audit["Hash-chained audit ledger (sha2)"]
    Server -->|"metrics on :9108"| Prom["Prometheus on :9090"]
    Scrape["deploy/prometheus/scrape.yml"] --> Prom
    Alerts["deploy/prometheus/alerts.yml"] --> Prom
    Quadlet["deploy/quadlets/lazypod-server.container"] -.->|"rootless deployment"| Server
    Systemd["deploy/systemd/lazypod-server.service"] -.-> Server
```

## Runtime Flow

### Local TUI flow

```mermaid
sequenceDiagram
    participant U as Operator
    participant T as lazypod TUI (ratatui)
    participant C as lazypod-core
    participant P as podman / docker CLI

    U->>T: keypress (crossterm event)
    T->>C: list containers / pods / images
    C->>P: std::process::Command (ps, pod ps, images --format json)
    P-->>C: JSON output
    C-->>T: parsed domain models
    T-->>U: rendered dashboard + contextual help bar
    U->>T: start / stop / remove / shell action
    T->>C: engine operation
    C->>P: podman stop / start / rm / exec
    P-->>C: result
    C-->>T: refreshed state
```

### Remote monitoring flow

```mermaid
sequenceDiagram
    participant D as lazypod-desktop (GPUI)
    participant S as lazypod-server (axum, :8080)
    participant C as lazypod-core
    participant P as podman CLI
    participant A as Audit ledger
    participant M as Prometheus (:9090)

    D->>S: GET /api/v1/containers (bearer token)
    S->>C: engine query
    C->>P: podman ps --format json
    P-->>C: container JSON
    C-->>S: domain models
    S-->>D: JSON response
    D->>S: WebSocket subscribe (live logs / events)
    S-->>D: streamed updates
    Note over S,A: With the actions feature enabled, POST actions are appended to the hash-chained audit ledger
    S->>A: append audit entry (sha2 chain)
    M->>S: scrape metrics on 127.0.0.1:9108
    S-->>M: Prometheus exposition format
```

Pairing: the server generates a `lazypod://pair?u=...&t=...` payload (see `crates/lazypod-server/src/pairing.rs`) rendered as a QR code via the `qrcode` crate so clients can bootstrap the base URL and token.

## Directory Structure

| Path | Role |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | Workspace root; also the `lazypod` TUI package (v0.2.0, edition 2021) |
| `src/` | TUI source (UI, popups, keybindings) for the root `lazypod` binary |
| `crates/lazypod-core/` | Shared domain models and engine abstraction (`src/`, `tests/`) |
| `crates/lazypod-server/` | Headless axum REST server: `config.rs`, `metrics.rs`, `pairing.rs`, audit, TLS (`src/`, `tests/`) |
| `crates/lazypod-desktop/` | GPUI desktop client |
| `contracts/api/v1/` | Versioned API contract artifacts for `/api/v1` |
| `deploy/env/lazypod.env.example` | Environment template (`LAZYPOD_LISTEN_ADDR`, `LAZYPOD_METRICS_ADDR`) |
| `deploy/quadlets/lazypod-server.container` | Rootless Podman Quadlet unit (publishes `127.0.0.1:9108:9108`) |
| `deploy/systemd/lazypod-server.service` | systemd unit for the server |
| `deploy/prometheus/scrape.yml`, `deploy/prometheus/alerts.yml` | Scrape config targeting `127.0.0.1:9108` and alert rules |
| `deploy/logrotate/lazypod-audit` | Log rotation for the audit ledger |
| `deploy/scripts/backup-lazypod.sh`, `deploy/scripts/restore-lazypod.sh` | Backup and restore scripts |
| `docs/` | Sphinx documentation (`conf.py`, `index.rst`, `architecture.rst`, `security.rst`, `operations.rst`, `keybindings.rst`, ...) |
| `docs/architecture/decisions/` | Architecture decision records |
| `docs/generated/dependency-licenses.md` | Generated dependency license report |
| `Taskfile.yml` | Task runner: build/test tasks and Prometheus infra pod (`PROM_PORT`, default 9090) |
| `sut.yaml` | System-under-test config (`base_url: http://127.0.0.1:8080`) |
| `pc.toml` | PyCentric project manifest (layer L0, dual-licensed, internal tier) |
| `design.md`, `agents.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md` | Design notes, agent guidance, and community/process docs |

## Dependencies & Surfaces

### PyCentric surfaces

| Surface | Status | Target |
| --- | --- | --- |
| TUI | required | rust-ratatui (root `lazypod` package) |
| UI | required | rust-gpui (`crates/lazypod-desktop`) |
| CLI | required | rust-clap (`clap` 4.5 derive, used by `lazypod-server`) |
| MCP | none | none |

### Key workspace dependencies

| Dependency | Version | Used for |
| --- | --- | --- |
| `ratatui` / `crossterm` | 0.30.2 / 0.28 | TUI rendering and terminal events |
| `lazypod-core` | path crate | Shared domain + engine layer for TUI, server, desktop |
| `tokio` | 1.36 (full) | Async runtime |
| `axum` | 0.8.9 (`ws` feature) | REST + WebSocket server |
| `hyper`, `hyper-util`, `tower`, `tower-http` | 1.x / 0.5 / 0.7 | HTTP plumbing and tracing middleware |
| `clap` | 4.5 (derive) | Server CLI argument parsing |
| `rustls`, `tokio-rustls`, `rustls-pki-types` | 0.23 / 0.26 / 1.15 | TLS with file-based PEM loading |
| `argon2`, `sha2`, `subtle`, `rand`, `base64` | 0.5.3 / 0.10 / 2.6 / 0.10 / 0.22 | Credential hashing, audit hash chain, constant-time comparison, tokens |
| `metrics`, `metrics-exporter-prometheus` | 0.24 / 0.18 | Prometheus exporter on `:9108` |
| `serde`, `serde_json`, `serde_urlencoded`, `chrono`, `uuid` | 1.0 / 1.0 / 0.7 / 0.4 / 1.25 | Serialization, timestamps, IDs |
| `qrcode` | 0.14.1 | Pairing QR codes (`lazypod://pair`) |
| `arboard`, `shlex`, `async-trait`, `anyhow`, `thiserror`, `regex`, `which`, `futures-util` | various | Clipboard, shell quoting, traits, errors, engine discovery |
| `tracing`, `tracing-subscriber` | 0.1 / 0.3 | Structured logging with env-filter |

## Deployment & Operations

- **Rootless Quadlet**: `deploy/quadlets/lazypod-server.container` runs the server under rootless Podman, publishing only the loopback metrics port (`127.0.0.1:9108:9108`).
- **systemd**: `deploy/systemd/lazypod-server.service` for host-managed deployments; environment comes from `deploy/env/lazypod.env.example`.
- **Observability**: Prometheus (started via `Taskfile.yml` on `PROM_PORT`, default 9090) scrapes `127.0.0.1:9108` per `deploy/prometheus/scrape.yml`; `deploy/prometheus/alerts.yml` alerts when the scrape target reports `up == 0` for more than 2 minutes.
- **Audit durability**: `deploy/logrotate/lazypod-audit` rotates audit logs; `deploy/scripts/backup-lazypod.sh` and `deploy/scripts/restore-lazypod.sh` handle backup/restore.
- **Load/smoke config**: `sut.yaml` points tests at `http://127.0.0.1:8080`.

## Security Model

- The server is **read-only by default**; mutating endpoints (`POST .../actions/...`) require building with `--features actions`.
- All default binds are loopback (`127.0.0.1`); TLS is available via `rustls`.
- Every mutating action is recorded in a hash-chained audit ledger (`sha2`), making tampering detectable.
- Credentials are hashed with `argon2`; token comparisons use `subtle` for constant-time behavior.
- Details live in `docs/security.rst` and `SECURITY.md`.
