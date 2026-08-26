Security Model
==============

This document defines the security posture of the Lazypod server component: its threat model, authentication and authorization design, hash-chained audit trail, secret redaction pipeline, rate limiting policy, and transport guidance, developed by **PyCentric**.

Threat Model Summary
--------------------

The model is STRIDE-lite: each row pairs an attacker goal with the concrete mitigation shipped in this codebase. Anything not listed here is out of scope by explicit decision, not omission.

.. list-table::
   :widths: 18 34 48
   :header-rows: 1

   * - Threat
     - Attack Path
     - Mitigation
   * - Token theft
     - Bearer token read from process listing, shell history, or disk compromise.
     - Tokens are never passed as argv or environment values at spawn time; enrollment reads from a token file (``LAZYPOD_API_TOKEN_FILE``, mode ``0640 root:lazypod``). Argon2id hashing prevents recovery of the raw token from stored state. Rotation is a first-class audit event.
   * - Man-in-the-middle
     - Network interception between client and server on a non-loopback hop.
     - Default listener binds ``127.0.0.1`` only. Remote exposure requires explicit TLS termination (see `Transport Security`_). No plaintext listener is ever auto-bound to a routable interface.
   * - argv smuggling via resource ids
     - Malicious container/image/volume id (e.g. embedded ``;`` or newline) injected into a spawned engine command.
     - All ids are passed as discrete argv elements via ``tokio::process::Command`` argument vectors; no string interpolation into a shell line occurs. Ids are validated against a strict charset before use.
   * - Inspect/log secret leakage
     - Container env vars, bind-mount sources, or image labels surfaced through inspect output or log streams into shared terminals or copied text.
     - Four-layer redaction pipeline (see `Secret Redaction`_): typed output wrappers, tracing scrubbing, pre-serialization payload stripping of ``Config.Env`` and ``Mounts.Source``, and closed error codes only.
   * - Log-stream denial of service
     - Adversarial client holds many websocket log streams open or requests unbounded follow streams, exhausting file descriptors or memory.
     - Stream opens are capped at 12/min per token, concurrent stream count is bounded, and streamed output is capped at 500 lines per request.
   * - Supply chain compromise
     - Malicious or hijacked upstream crate enters the build.
     - Zero strong-copyleft and zero unaudited dependencies (see :doc:`dependencies`); pinned versions reviewed per release; builds are reproducible from the checked-in lockfile.

Authentication & Authorization
------------------------------

**Paired bearer tokens** are the sole credential class. Enrollment hashes the raw token with **Argon2id** (m=64 MiB, t=3, p=4) before any persistence; verification uses a **constant-time comparison** to prevent timing oracles.

- **Session cache**: successful verifications populate a session cache with a **300 s TTL**, so repeated requests do not re-run the memory-hard hash on every call.
- **Step-up verification**: mutating or sensitive actions require a *fresh* verify performed no more than **60 s** before the action executes. A cached session older than that window triggers re-verification against the Argon2id hash.
- **Read-only by default, enforced by route absence**: the compile-time cargo feature ``actions`` is OFF in release defaults. With the feature disabled, mutation routes do not exist in the router table at all; there is no handler to reach, no flag to flip, no config to mis-set. Read-only operation is a property of the binary, not of runtime configuration.
- **Exec permanently excluded**: interactive exec into containers is not implemented behind any feature flag and is rejected at the route level in every build configuration.

Audit Trail
-----------

Every security-relevant event is appended to a **hash-chained JSONL** file under ``LAZYPOD_AUDIT_DIR``. Each record carries:

.. code-block:: json

    {
      "v": 1,
      "seq": 1042,
      "ts": "2026-08-24T09:14:07.331Z",
      "request_id": "9f2c8a4e",
      "actor": "tok_ops_01",
      "src_ip": "127.0.0.1",
      "event": "ActionAccepted",
      "target": "container/web-prod",
      "outcome": "ok",
      "latency_ms": 41,
      "details": {"action": "stop"},
      "prev_hash": "b71c..."
    }

Each record's hash covers its full body plus the previous record's hash, so any deletion, reorder, or in-place edit breaks the chain detectably.

Event Catalog
~~~~~~~~~~~~~

.. list-table::
   :widths: 28 72
   :header-rows: 1

   * - Event
     - Emitted When
   * - ``ServerStart``
     - Listener binds successfully; carries binary version and enabled features.
   * - ``ConfigLoaded``
     - Configuration file parsed and validated; carries sanitized config fingerprint.
   * - ``TokenEnrolled`` / ``TokenRotated``
     - A new bearer token is enrolled, or an existing token is replaced.
   * - ``AuthSuccess`` / ``AuthFailure``
     - Any bearer-token verification resolves, pass or fail.
   * - ``ActionAttempted``
     - A mutating request passes auth and enters the action path.
   * - ``ActionAccepted`` / ``ActionRejected``
     - The engine command was dispatched, or refused (policy, rate limit, audit unavailable).
   * - ``LogStreamOpened`` / ``LogStreamClosed``
     - A websocket log stream begins or terminates.
   * - ``LockoutApplied`` / ``LockoutLifted``
     - Failure thresholds trip a lockout, or the lockout expires/is lifted.
   * - ``AuditWriteFailed``
     - The audit writer could not persist an event; always paired with fail-closed behavior.
   * - ``ServerStop``
     - Graceful shutdown completes; final chain link is sealed.

Fail-Closed Semantics
~~~~~~~~~~~~~~~~~~~~~

Mutations depend on the audit pipeline being healthy. If the audit writer cannot confirm persistence, the server responds **503 audit_unavailable** and performs **zero engine spawns**: no container command reaches ``docker``/``podman`` while the trail is dark. Reads may continue degraded, but nothing mutates state outside the record.

Chain Verification
~~~~~~~~~~~~~~~~~~

Ship the audit directory to any host with the binary and verify integrity offline:

.. code-block:: bash

    lazypod audit-verify --audit-dir /var/log/lazypod/audit

Exit code ``0`` prints the last valid sequence number and head hash; exit code ``1`` reports the exact sequence where the chain breaks.

Secret Redaction
----------------

Redaction is enforced at four independent points so a single missed guard does not leak secrets:

1. **Typed wrappers ban ``{:?}`` on process output.** Raw engine stdout/stderr is wrapped in newtype types that implement ``Display`` with redaction applied and deliberately do not forward debug formatting; ``{:?}`` on them yields redacted placeholder text, not contents.
2. **Tracing layer deny-list scrubbing.** A ``tracing`` layer rewrites any field whose key matches the deny-list (env, labels, mounts, token, password) before emission to journald.
3. **Pre-serialization payload scrub.** Before any inspect/payload struct is serialized toward a client or log sink, ``Config.Env`` and ``Mounts.Source`` entries are stripped unconditionally.
4. **Closed error codes only.** Error responses expose fixed machine codes (e.g. ``auth_failed``, ``rate_limited``, ``audit_unavailable``); underlying engine stderr never reaches the wire.

Rate Limits & Lockout
---------------------

Limits are enforced per source identity (IP for unauthenticated traffic, token for authenticated traffic).

.. list-table::
   :widths: 22 26 52
   :header-rows: 1

   * - Bucket
     - Limit
     - Notes
   * - Auth attempts
     - 10 / min / IP
     - Applies before token validation; protects the Argon2id verify path itself.
   * - Reads
     - 60 / min / token
     - Covers list, inspect, and metadata endpoints.
   * - Log-stream opens
     - 12 / min, max 500 lines
     - Both new-stream rate and per-request streamed line ceiling.
   * - Actions (per token)
     - 10 / min / token
     - Mutating endpoints; feature-gated as described above.
   * - Actions (instance)
     - 30 / min global
     - Instance-wide ceiling regardless of token count.
   * - Lockout trigger
     - 5 failures / 15 min / token **AND** 20 failures / 15 min / IP
     - Either threshold trips an independent lockout on its dimension.
   * - Lockout backoff
     - Exponential, capped at 15 min
     - Repeated lockouts extend the window up to the cap; every transition emits ``LockoutApplied``/``LockoutLifted``.

Transport Security
------------------

The server speaks plain HTTP on loopback by default and delegates TLS to the operator:

- **Reverse proxy (recommended)**: terminate TLS in nginx/Caddy/traefik in front of the listener; keep the Lazypod listener bound to ``127.0.0.1`` and let the proxy own certificates, ALPN, and cipher policy.
- **Self-signed + pinning (alternative)**: for point-to-point links without a proxy, generate a self-signed certificate and pin it (or its SPKI hash) in clients; rotate by enrolling the new cert before retiring the old one.

.. note::

    The listener binds ``127.0.0.1`` unless ``LAZYPOD_LISTEN_ADDR`` explicitly overrides it. Binding a routable interface without TLS termination in front is an unsupported deployment.

Off-Host Audit Shipping (TODO)
------------------------------

Shipping the audit trail off-host is a deferred decision. Candidate mechanisms under evaluation:

- **journald Forward Secure Sealing (FSS)**: seal journald files so tampering is cryptographically evident, ship sealed journals off-host.
- **Chained-JSONL forwarding**: tail the audit JSONL directly and forward records (chain intact) to a collector.
- **Remote syslog**: relay audit events through rsyslog/journald's native forwarding.

**Revisit trigger**: a multi-server fleet. Until Lazypod deployments routinely span more than one server, single-host retention (logrotate plus local chain verification) is deemed sufficient, and adding a shipping dependency would be premature complexity.

Audit Log Personal Data Governance

The audit ledger records ``src_ip`` and ``actor`` per event. IP addresses are
personal information under POPIA and GDPR; processing rests on legitimate
interest (security incident response) with purpose limitation to operating
and auditing the deployment. Retention follows the operations policy (90
days rotated, then deleted); entries are never shared off-host while the
off-host shipping decision remains deferred. Operators should treat ledger
files as confidential (mode 0640) and honour deletion requests by rotating
or truncating affected segments where lawful.

Pairing QR Display Discipline

The pairing QR encodes the live credential and is therefore a displayable
secret: it is rendered only to the interactive terminal surface (boot or
``lazypod-server pairing-qr``) and never passes through the tracing or log
pipeline (enforced by a capture-writer regression test). Rotation via
``pairing-qr`` invalidates prior codes; operators should avoid photographing
or screenshotted-sharing the symbol and prefer re-rendering on demand.
