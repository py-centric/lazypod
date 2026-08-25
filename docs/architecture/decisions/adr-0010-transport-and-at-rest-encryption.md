# ADR-0010: Opt-In rustls Transport Termination and Plaintext Integrity-Chained Ledger at Rest

- **Status**: ACCEPTED
- **Date**: 2026-08-25
- **Deciders**: Lead Architect, Maintainers

## Context

The server currently speaks plain HTTP on a loopback-default listener and
persists audit events as plaintext JSONL rows protected only by their SHA-256
hash chain. Two transport/storage questions needed settling before the server
is deployed beyond a single user host:

1. **Transport**: remote clients (Flutter frontends over LAN/VPN, scripted
   API consumers) send `Authorization: Bearer` credentials in clear text.
   Loopback binds are safe by construction, but any non-loopback bind needs
   an encryption story. Requiring every operator to run nginx or Caddy in
   front of a single-user desktop daemon is disproportionate, while shipping
   plaintext-only forecloses legitimate remote deployments.
2. **At rest**: the audit ledger must survive tampering (it does: hash chain,
   offline verifier, fail-safe fallback sink), but the question remained
   whether record payloads should additionally be encrypted at rest.

## Decision

### Transport: opt-in in-process TLS termination via rustls

When BOTH `LAZYPOD_TLS_CERT` (certificate chain, PEM) and `LAZYPOD_TLS_KEY`
(private key, PEM) are set, the main API listener terminates TLS in-process:
rustls (`ring` provider) wraps each accepted TCP stream, and hyper serves
HTTP/1.1 per connection with per-connection graceful shutdown. When neither
variable is set, the plain loopback HTTP default is byte-for-byte unchanged.
Setting exactly one variable fails startup with a descriptive error: a
half-configured TLS deployment must never silently downgrade to plaintext.

Certificate provisioning is deliberately unmanaged: operators supply material
from an internal CA, self-signed roots included, for host-local or
VPN-reachable trust domains. The metrics listener stays plain HTTP on
loopback under all configurations; it is never exposed off-host.

### At rest: integrity-chained plaintext ledger retained; payload encryption rejected

Audit records remain readable JSONL protected by the existing SHA-256 hash
chain. Full payload encryption (envelope or column-level) is rejected because
audit verifiability and off-host tooling require readable records:

- The offline `lazypod-server audit-verify` CLI and external collection
  pipelines (journald shippers, SIEM ingestion, incident triage with standard
  text tooling) operate directly on ledger bytes.
- In typical single-host deployments the threat model for disk reads is the
  same actor that would hold any data key stored on that host, so encryption
  adds key-management burden without removing the realistic disclosure path.

Compensating controls keep the plaintext posture defensible:

- File permissions baseline: ledger directory `0750`, ledger files `0640`;
  startup hardening rejects world-writable paths and symlinked ledgers/dirs
  outright (fail-closed validation).
- Redaction layer: secrets and sensitive fields are scrubbed before write,
  so the plaintext on disk is already minimized.
- Fail-closed pipeline: when the primary or fallback sink cannot accept
  writes, the audit gate refuses mutating requests rather than continuing
  unaudited; startup runs a round-trip self-test against the chain verifier.

Full-disk encryption (LUKS/bitlocker) remains the recommended blanket control
for hosts where physical or snapshot-level disclosure is in scope.

## Alternatives Considered

### Transport alternatives matrix

| Option | Verdict | Rationale |
| --- | --- | --- |
| In-process rustls termination | ACCEPTED | Zero extra processes; matches single-binary distribution; opt-in keeps loopback default untouched; ring-backed rustls avoids C-heavy TLS stacks and integrates with tokio natively. |
| Mandatory nginx / Caddy external gateway | REJECTED as requirement (valid deployment choice) | Adds an uninstallable-for-some moving part (container-in-container, TUI users without root); config drift between gateway profiles and app auth; still documented as the preferred pattern for public internet exposure where ACME automation is wanted. |
| Plaintext-only (no TLS ever) | REJECTED | Bearer tokens cross non-loopback hops in clear; replay/eavesdropping risk makes remote deployments unsafe; also blocks future mTLS use cases. |

### At-rest alternatives matrix

| Option | Verdict | Rationale |
| --- | --- | --- |
| Hash-chained plaintext + compensating controls | ACCEPTED | Verifiable offline, greppable by ops tooling, redacted at write, permission-hardened and fail-closed. |
| Encrypted-at-rest payloads (Fernet/AEAD per record) | REJECTED | Breaks offline verification and off-host triage; key custody collapses to the same host in single-node threat models; rotation/recovery complexity lands on end users. |
| External append-only store (database/SIEM as sole sink) | DEFERRED | Useful at fleet scale, but introduces a network dependency into the fail-closed audit path of a desktop-first tool; revisit if a hosted multi-tenant deployment appears. |

## Operational & Observability Footprint

Startup logs include `tls=true/false`; TLS handshake failures log at warn,
post-handshake connection errors at debug (probes and port scans stay noisy
but bounded). ALPN advertises `http/1.1`; HTTP/2 can be layered later without
contract changes. Env variables join the configuration surface documented in
the operations guide; no new metrics emitted for step one (transport latency
SLOs ride the request-duration histogram family).

## Licensing & Supply Chain Audit

Dependencies introduced (all vendored via cargo, no system libraries):
`rustls` (Apache-2.0 OR MIT OR ISC), `tokio-rustls` (MIT OR Apache-2.0),
`hyper` / `hyper-util` (MIT OR Apache-2.0), transitive `ring`
(ISC AND OpenSSL derived), `rustls-pki-types`, `rustls-webpki`. No `openssl`
system dependency is introduced; crypto provider is pinned to `ring` to avoid
the aws-lc-rs build toolchain. rcgen was evaluated for test certificate
generation and rejected: static PEM fixtures embedded in unit tests cover the
same surface without a new dev-dependency.

## Migration Strategy

Pure addition: default deployments observe zero behavior change (no env vars
set means the pre-existing plain HTTP loopback path). Remote deployments
adopt TLS by setting both variables and restarting; rollback is unsetting the
variables. No wire contract change; OpenAPI unaffected (scheme-level note
deferred to docs refresh).

## Related

- [adr-0006-paired-token-authn.md](adr-0006-paired-token-authn.md) (bearer credentials that motivate hop encryption)
- [adr-0005-read-only-default-posture.md](adr-0005-read-only-default-posture.md) (fail-closed philosophy shared by the audit gate)
