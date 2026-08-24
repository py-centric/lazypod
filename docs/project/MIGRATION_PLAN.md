# Lazypod Server - Deployment & Migration Plan

Operational rollout guide for the remote-monitoring server and Android
client. Decisions: `docs/architecture/decisions/`; threat model:
`docs/security.rst`; day-2 ops: `docs/operations.rst`. Last updated:
2026-08-24.

## 0. Component inventory

| Artifact | Source | Notes |
| --- | --- | --- |
| `lazypod-server` binary | `cargo build --release -p lazypod-server` | Default build is read-only; `--features actions` adds stop/start |
| systemd unit | `deploy/systemd/lazypod-server.service` | Hardened; dedicated `lazypod` user |
| env template | `deploy/env/lazypod.env.example` | `0640 root:lazypod` at `/etc/lazypod/lazypod.env` |
| logrotate rules | `deploy/logrotate/lazypod-audit` | Daily, keep 90 |
| Prometheus configs | `deploy/prometheus/*.yml` | Merge into existing instance (already running) |

## Phase A - First-server install

1. Create identity and directories:

   ```sh
   sudo useradd --system --no-create-home --shell /usr/sbin/nologin lazypod
   sudo usermod -aG docker,podman lazypod        # engine socket groups
   sudo mkdir -p /etc/lazypod /var/log/lazypod/audit
   sudo chown -R root:lazypod /etc/lazypod
   sudo chown -R lazypod:lazypod /var/log/lazypod
   sudo chmod 0750 /var/log/lazypod /var/log/lazypod/audit
   ```

2. Install binary and configs:

   ```sh
   sudo install -m 0755 target/release/lazypod-server /usr/local/bin/
   sudo install -m 0644 deploy/systemd/lazypod-server.service /etc/systemd/system/
   sudo cp deploy/env/lazypod.env.example /etc/lazypod/lazypod.env
   sudo chmod 0640 /etc/lazypod/lazypod.env && sudo chown root:lazypod /etc/lazypod/lazypod.env
   # edit LAZYPOD_LISTEN_ADDR if a reverse proxy fronts another port
   ```

3. First boot provisions the API token: start once with
   `sudo -u lazypod lazypod-server serve`, capture the one-time plaintext
   token from stdout (`<hash>.token` sibling appears next to
   `LAZYPOD_API_TOKEN_FILE`; delete it after enrolling devices), then:

   ```sh
   sudo systemctl daemon-reload && sudo systemctl enable --now lazypod-server
   ```

4. Verify from the host only (default bind is loopback):

   ```sh
   curl -s localhost:8080/healthz            # {"status":"alive"}
   curl -s localhost:8080/version            # capabilities reflect build
   curl -s localhost:9108/metrics | head     # prometheus families
   ```

5. Wire monitoring: merge `deploy/prometheus/scrape.yml` into the running
   Prometheus config_dir and load `alerts.yml`; confirm
   `up{job="lazypod-server"} == 1`.

6. Install logrotate policy: `sudo cp deploy/logrotate/lazypod-audit
   /etc/logrotate.d/`.

## Phase B - Acceptance drills (record results in ops log)

1. **Auth**: request `/api/v1/snapshot` without a token -> 401 envelope;
   with the enrolled token -> 200.
2. **Read-only posture** (default build): POST to any action route -> 404
   (route absent), never 401/403.
3. **Audit ledger**: run one authed read; then
   `lazypod-server audit-verify --file /var/log/lazypod/audit/audit.jsonl`
   -> `result : OK`.
4. **Fail-closed drill** (actions build): point `LAZYPOD_AUDIT_DIR` at an
   unwritable path, attempt a mutation -> 503 `audit_unavailable` and zero
   engine subprocesses (verify via `podman events` or audit absence).
5. **Lockout drill**: five bad tokens from one host -> sixth (valid) gets
   code `locked`; entry visible in weekly digest.
6. Weekly digest dry-run: `scripts/weekly-digest.sh /var/log/lazypod/audit`.

## Phase C - Enabling stop/start (opt-in)

Risk gate first: confirm rate limiting active, metrics alerting loaded,
and operators accept that a leaked token can stop containers.

1. Rebuild with capability: `cargo build --release -p lazypod-server
   --features actions`.
2. Redeploy binary + `systemctl restart lazypod-server`.
3. Confirm `GET /version` now reports `"capabilities":["actions"]`.
4. Audit every mutation afterwards via the digest; watch
   `lazypod_auth_failures_total` and lockout events.

Rollback: redeploy the default-feature binary; routes disappear again.

## Phase D - Android client rollout

1. Install the signed APK on operator phones (GitHub Releases artifact).
2. Pair over trusted LAN/VPN: enter `http://<host>:8080` + the enrolled
   token. Token lives in platform Keystore only.
3. Stop/start buttons render only when the server advertises `actions`.
4. Lost phone: rotate credentials -
   `sudo -u lazypod lazypod-server token-rotate --token-file <path>`,
   restart service, re-pair remaining devices. (Per-device tokens land in
   M3; rotation currently revokes all clients.)

## Upgrades

- Client/server compatibility: additive `/api/v1` contract (ADR-0003);
  check `/version.api_version` before destructive client updates.
- Standard upgrade = replace binary, `systemctl restart`, re-run Phase B
  drills 1-3.
- The TUI and core crate upgrade independently of the server.

## Rollback & recovery

- Binary rollback: reinstall previous release artifact, restart.
- Ledger integrity incident: preserve all `audit.jsonl*` siblings,
  run `audit-verify` per file, treat seq gaps as an incident per
  `docs/security.rst`.
- Config errors fail startup loudly (world-writable/symlink paths are
  refused); fix path modes rather than bypassing checks.

## Open items tracked elsewhere

Auth rate-limit tuning under real load, WebSocket event stream
(ADR-0004), off-host ledger shipping decision (ADR-0005 TODO), per-device
tokens and revocation UX.
