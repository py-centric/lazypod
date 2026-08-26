Operations Guide
================

This guide covers running Lazypod server in production: the two logging pipelines, systemd hardening, retention policy, the metrics endpoint and alert rules, and the operational review workflow, developed by **PyCentric**.

Logging Pipelines
-----------------

Lazypod deliberately splits diagnostics from security telemetry. Operational logs flow through ``tracing`` to journald; audit events take a dedicated mpsc channel into a JSONL writer so a journald outage or rotation can never interleave with, throttle, or corrupt the hash chain. Metrics live on a separate loopback listener entirely.

.. mermaid::

   graph LR
       subgraph "Process: lazypod"
           APP[App / Dispatcher] -->|tracing spans & events| TRACE[tracing-subscriber]
           APP -->|"mpsc::Sender&lt;AuditEvent&gt;"| AUDITQ[Audit mpsc Channel]
           AUDITQ --> WRITER[Dedicated JSONL Writer Task]
           WRITER --> CHAIN["Hash-Chained Records<br/>(seq + prev_hash)"]
       end
       TRACE -->|stdout| JOURNALD[(journald<br/>ops logs)]
       CHAIN --> FILES[("audit/*.jsonl<br/>/var/log/lazypod")]
       METRICS[/metrics endpoint/] -->|"loopback 127.0.0.1:9108"| PROM[Prometheus scrape]

.. note::

    The audit writer is fail-closed for mutations (see :doc:`security`). If the channel backs up or the disk write fails, mutating requests return ``503 audit_unavailable`` rather than proceeding unlogged.

systemd Deployment
------------------

Ship the server as a hardened system unit. Essentials:

.. list-table::
   :widths: 38 62
   :header-rows: 1

   * - Directive
     - Value / Rationale
   * - ``User=`` / ``Group=``
     - Dedicated non-login user ``lazypod``; no shared service accounts.
   * - ``SupplementaryGroups=``
     - ``docker podman`` so the binary may spawn engine CLIs without root.
   * - ``ProtectSystem=``
     - ``strict``: entire filesystem hierarchy mounted read-only.
   * - ``ReadWritePaths=``
     - ``/var/log/lazypod``: the only writable path (audit JSONL destination).
   * - ``NoNewPrivileges=``
     - ``true``: blocks privilege escalation via setuid/setgid in child spawns.
   * - ``SystemCallFilter=``
     - ``@system-service``: restricts the syscall surface to the expected set.
   * - ``UMask=``
     - ``0027``: files created by the service are group-inaccessible and world-dark.
   * - ``StandardOutput=`` / ``StandardError=``
     - ``journal``: ops logs land in journald per the pipeline above.

Configuration is injected via an ``EnvironmentFile`` rather than argv or inline environment assignments. Conventions:

.. code-block:: bash

    # /etc/lazypod/lazypod.env  (mode 0640, owner root:lazypod)
    LAZYPOD_LISTEN_ADDR=127.0.0.1:8080
    LAZYPOD_API_TOKEN_FILE=/etc/lazypod/api_token
    LAZYPOD_AUDIT_DIR=/var/log/lazypod/audit
    LAZYPOD_LOG_LEVEL=info

The env file and the token file are both mode ``0640 root:lazypod``: readable by the service account, invisible to every other non-root user on the host.

Retention Policy
----------------

**Logrotate** owns the audit directory:

- rotate **daily**
- keep **90** rotations
- **compress** rotated segments
- recreate the active file with mode ``0640`` after rotation so the writer never loses its file permissions mid-stream

**journald** owns ops-log retention via drop-in caps:

.. code-block:: ini

    # /etc/systemd/journald.conf.d/lazypod.conf
    [Journal]
    SystemMaxUse=500M
    MaxRetentionSec=30day

Metrics & Alerting
------------------

.. note::

    Prometheus is ALREADY RUNNING externally and scrapes ``http://127.0.0.1:9108/metrics``. Do not deploy a second scraper or embed one; the listener exists solely for that external scrape.

Metric Catalog
~~~~~~~~~~~~~~

.. list-table::
   :widths: 34 66
   :header-rows: 1

   * - Metric
     - Meaning
   * - ``http_requests_total``
     - Cumulative request count by route, method, and status class.
   * - ``auth_failures_total``
     - Failed bearer-token verifications; feeds the lockout and burst alerts.
   * - ``active_websocket_streams``
     - Currently open log streams; watch against the stream-open caps.
   * - ``engine_command_duration_seconds``
     - Histogram of docker/podman CLI spawn-to-exit latency.
   * - ``audit_write_failures_total``
     - Count of failed audit persists; any sustained increase degrades mutations.
   * - ``audit_queue_depth``
     - Pending events in the audit mpsc channel; leading indicator of write trouble.
   * - ``build_info``
     - Constant gauge carrying version and enabled feature flags.

Minimal Alert Rules
~~~~~~~~~~~~~~~~~~~

.. list-table::
   :widths: 26 34 40
   :header-rows: 1

   * - Alert
     - Condition
     - Response Posture
   * - ServiceDown
     - Scrape target unreachable
     - Page; host or process is gone.
   * - AuthFailureBurst
     - > 20 failures / 5 min
     - Ticket; likely credential stuffing or misconfigured client.
   * - AuditPipelineDegreded
     - ``audit_write_failures_total`` increases OR queue depth trends up
     - Immediate page; mutations are failing closed, platform is partially down by design.
   * - EngineTimeoutSpike
     - p95 ``engine_command_duration_seconds`` jumps vs baseline
     - Investigate engine daemon health and host load.
   * - RefreshLagHigh
     - Data-refresh latency exceeds SLO threshold
     - Check dispatcher backlog and engine responsiveness.

Service Level Objectives
------------------------

The server commits to the constitution's SLO baseline, measured by the external
Prometheus instance over a rolling window:

.. list-table::
   :widths: 30 30 40
   :header-rows: 1

   * - Objective
     - Target
     - Window
   * - Availability
     - >= 99.9%
     - Rolling 30 days
   * - API latency (p95)
     - < 200 ms
     - Rolling 30 days
   * - API latency (p99)
     - < 500 ms
     - Rolling 30 days

Error Budget Governance
~~~~~~~~~~~~~~~~~~~~~~~

A 99.9% availability target leaves an error budget of roughly **43 minutes** of
allowable failed service per rolling 30 days (or the equivalent burn across the
latency objectives). Governance thresholds:

- **> 50% budget depletion**: mandatory architecture review before further
  feature work; findings feed the weekly digest below.
- **100% depletion**: feature deployment freezes in favor of stability fixes
  until the recovered window lifts consumption back under the threshold.

Measurement Sources
~~~~~~~~~~~~~~~~~~~

.. list-table::
   :widths: 26 42 32
   :header-rows: 1

   * - SLO
     - Metric (measurement source)
     - Notes
   * - Availability
     - ``up{job="lazypod-server"}`` over the rolling window (scrape success of the loopback :9108 listener)
     - Immediate outages page via ServiceDown; the SLO tracks the aggregate ratio.
   * - API latency p95 / p99
     - ``http_request_duration_seconds`` histogram buckets reduced with ``histogram_quantile``
     - Recorded at the router boundary so auth middleware cost is included.
   * - Error budget burn
     - Derived from the two sources above (availability shortfall plus latency-SLO burn)
     - ``auth_failures_total`` is adjacent security signal feeding AuthFailureBurst, not the availability budget.

.. note::

    Honest status of the measurement chain: long-term storage and alerting
    rules exist in ``deploy/prometheus/alerts.yml`` and the scrape job fragment
    in ``deploy/prometheus/scrape.yml``, both merged into the pre-existing
    external Prometheus. Of the three sources above, ``up`` and the
    auth-failure counter are emitted today; the request-duration histogram is
    the designated latency source but its emission point at the router boundary
    is not yet wired into the server binary, so latency SLO reporting starts
    only once that instrument lands. Until then, latency figures must not be
    quoted as SLO evidence.

Operational Review Workflow
---------------------------

Weekly review queries (adjust unit name to your deployment):

.. code-block:: bash

    # All auth failures from the last week, with source IPs
    journalctl -u lazypod --since "7 days ago" \
        | grep 'event=AuthFailure'

    # Action rejections: policy and rate-limit refusals
    journalctl -u lazypod --since "7 days ago" \
        | grep 'event=ActionRejected'

    # Lockout transitions
    journalctl -u lazypod --since "7 days ago" | grep 'event=Lockout'

Verify the audit chain after any log shipping or archival job:

.. code-block:: bash

    lazypod audit-verify --audit-dir /var/log/lazypod/audit

Weekly Digest Checklist
~~~~~~~~~~~~~~~~~~~~~~~

1. Run ``audit-verify``; confirm exit ``0`` and record last sequence number and head hash.
2. Review ``AuthFailureBurst`` occurrences; confirm each maps to a known IP or was lockout-contained.
3. Confirm zero ``AuditWriteFailed`` events; any occurrence requires a storage post-mortem note.
4. Check ``active_websocket_streams`` peak against the 12/min open cap; investigate clients near the limit.
5. Skim ``ActionRejected`` reasons for repeated policy denials indicating tooling misconfiguration.
6. Verify logrotate completed daily and compressed archives exist back through the retention window.

Schema Evolution

Every audit record carries a schema version (``v``). Consumers MUST accept
records whose ``v`` is greater than the version they were built for by
persisting them verbatim (never dropping data) and flagging unknown fields
as informational only. Breaking schema changes bump the major version and
are announced in the changelog before any producer ships them.

Retention Rationale

The 90-day rotation window balances forensic usefulness (incident lookback
well beyond typical discovery lag) against disk ceiling (~700 MB worst case);
longer windows require an explicit compliance driver and should adopt the
off-host shipping path once selected.

First-Boot Pairing QR

On first boot the server prints the one-time pairing credential together
with a scannable QR encoding ``LAZYPOD_PAIRING_BASE_URL`` (default: listen
address). Operators pair by scanning with the Android app; terminals narrower
than ~41 columns fall back to text-only output, and
``lazypod-server pairing-qr`` re-renders on demand after rotation. Full
validation steps live in ``specs/001-qr-pairing/quickstart.md``.
