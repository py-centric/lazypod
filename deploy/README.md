# Lazypod Server Deployment Guide

Production installation for the `lazypod-server` axum backend. Perform the
steps in order; each step assumes the previous one succeeded.

Source artifacts live in this directory:

```
deploy/
  systemd/lazypod-server.service   hardened unit file
  env/lazypod.env.example          environment template
  logrotate/lazypod-audit          audit rotation policy
  prometheus/scrape.yml            scrape job fragment (merge, do not deploy)
  prometheus/alerts.yml            alert rules fragment (merge, do not deploy)
```

## Prerequisites

- The release binary built and installed to `/usr/local/bin/lazypod-server`
  (for example via `task server:build` followed by copying
  `target/debug/lazypod-server`, or a packaging pipeline).
- A running container runtime (`podman` or `docker`) if the server must drive
  containers on behalf of TUI clients.
- Root access on the target host.

## Step 1: Create the system user

Dedicated unprivileged account with no login shell and home under the state
directory. Add it to the runtime socket groups so the server can control
containers without elevated privileges:

```bash
sudo useradd --system \
    --home-dir /var/lib/lazypod \
    --shell /usr/sbin/nologin \
    lazypod
sudo usermod -aG docker,podman lazypod
```

## Step 2: Create directories and set modes

`/var/lib/lazypod` is created automatically by the unit's
`StateDirectory=lazypod`; create only config and log paths manually:

```bash
sudo mkdir -p /etc/lazypod
sudo mkdir -p /var/log/lazypod/audit
sudo chown -R lazypod:lazypod /var/log/lazypod
sudo chmod 0750 /etc/lazypod
sudo chmod 0750 /var/log/lazypod /var/log/lazypod/audit
```

## Step 3: Place the environment file

Copy the template and lock it down (readable by root and the service group
only):

```bash
sudo install -o root -g lazypod -m 0640 \
    deploy/env/lazypod.env.example /etc/lazypod/lazypod.env
# Edit listen address, token path and log level as needed:
sudo $EDITOR /etc/lazypod/lazypod.env
```

## Step 4: Install and enable the systemd unit

```bash
sudo install -m 0644 \
    deploy/systemd/lazypod-server.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now lazypod-server.service
systemctl status lazypod-server
journalctl -u lazypod-server -f   # follow startup logs (Ctrl+C to exit)
```

Verify health once running:

```bash
curl -fsS http://127.0.0.1:8080/healthz
curl -fsS http://127.0.0.1:9108/metrics | head
```

## Step 5: Install the logrotate policy

Keeps 90 days of daily audit rotations, compressing all but the newest
generation (`delaycompress` lets writers drain safely):

```bash
sudo install -m 0644 \
    deploy/logrotate/lazypod-audit /etc/logrotate.d/lazypod-audit
sudo logrotate -d /etc/logrotate.d/lazypod-audit   # dry-run validation
```

## Step 6: Merge Prometheus configuration

Prometheus is already running externally on this host or nearby: do NOT start
a second instance. Merge both fragments into its existing `config_dir` layout,
then reload:

```bash
sudo install -m 0644 \
    deploy/prometheus/scrape.yml /etc/prometheus/scrape.d/lazypod-scrape.yml
sudo install -m 0644 \
    deploy/prometheus/alerts.yml /etc/prometheus/rules.d/lazypod-alerts.yml
# Adjust paths to match the external instance's scrape_config / rule_files
# includes, then:
sudo systemctl reload prometheus
# Or without systemd: killall -HUP prometheus, or POST /-/reload.
```

Confirm ingestion at the Prometheus UI: query `up{job="lazypod-server"}`.

Alerts shipped (see `alerts.yml` for thresholds and annotations):

| Alert                        | Condition                                   | Severity |
|------------------------------|---------------------------------------------|----------|
| LazypodServiceDown           | `up == 0` for 2m                            | critical |
| LazypodAuthFailureBurst      | auth failures > 20 in 5m                    | warning  |
| LazypodAuditPipelineDegraded | audit write failures or drops in 5m         | critical |
| LazypodEngineTimeoutSpike    | engine timeouts > 5 per 10m for 5m          | warning  |
| LazypodRefreshLagHigh        | refresh lag > 5s for 2m                     | warning  |

## Step 7: First boot enrollment token

The server reads a hashed enrollment token from
`LAZYPOD_API_TOKEN_FILE` (default `/etc/lazypod/server-token.hash`) on first
boot. Generate a strong random token, persist only its Argon2id hash in PHC
string format, and hand the plaintext to the enrolling TUI client out of band:

```bash
TOKEN="$(openssl rand -base64 32)"
SALT="$(openssl rand -hex 16)"
printf '%s' "$TOKEN" | argon2 "$SALT" -id -e | sudo tee /etc/lazypod/server-token.hash > /dev/null
sudo chown root:lazypod /etc/lazypod/server-token.hash
sudo chmod 0640 /etc/lazypod/server-token.hash
unset TOKEN SALT
sudo systemctl restart lazypod-server
```

Note: the `argon2` CLI is provided by the `argon2` package (Debian/Ubuntu) or
equivalent. If it is unavailable, produce the hash with any Argon2id library
binding; the server accepts standard PHC-encoded strings only.

## Verification checklist

- [ ] `systemctl is-active lazypod-server` returns `active`
- [ ] `/healthz` responds HTTP 200 on the configured listen address
- [ ] `/metrics` exposes `up`, `auth_failures_total`, audit counters
- [ ] Prometheus shows the `lazypod-server` target as UP
- [ ] `logrotate -d` completes without errors against the installed policy
- [ ] Enrollment token hash present, mode `0640`, owner `root:lazypod`
