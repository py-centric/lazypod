# Constitution Adherence Audit - v2 (Post-Remediation)

Date: 2026-08-25 | Scope: full repository | Re-audit after P0-P2 remediation
Prior report: see git history (`docs(project): add constitution adherence audit report`).

## Scorecard Delta

| Area | v1 Verdict | v2 Verdict | Notes |
| --- | --- | --- | --- |
| I. TDD | PARTIAL | PARTIAL | 185 default + 148 actions Rust tests green; Flutter 24 green; rstest still missing in server crate; root dev-dep dead |
| II. Security-First | FAIL | PARTIAL | Ignore lists, dual-license, author identity fixed; TLS/at-rest and SBOM/trivy remain open |
| III. Code Quality | PARTIAL | **PASS** | Zero files >500 lines (max 450); clippy pedantic clean; em-dash ban holds |
| IV. Documentation | PARTIAL | **PASS** | Exact-pin generated inventory in Sphinx; ADRs retrofitted; `-W` build zero warnings in CI; dartdoc/rustdoc linkage still absent (minor) |
| V. Version Control | PASS* | **PASS** | Pre-commit hooks installed (fmt/clippy/em-dash/conventional); commit-hygiene CI job added |
| Web API standards | FAIL | **PASS** | RFC 7807 problem+json; Idempotency-Key enforced (400/409); traceparent parsed/echoed; deviation ADRs 0008/0009 ratified |
| Observability/SLO | FAIL | PARTIAL | SLO section + error-budget policy documented; readiness/liveness live; SIGTERM handled; OTel SDK, latency histogram emission, retry/backoff-jitter open |
| Frontend UX | FAIL | PARTIAL | Branding, EmptyState+CTA, offline banner, stale-cache fallback, retry parity shipped; adaptive 600/840 shell open; suite lean (24) |
| Task Runner | PARTIAL | PARTIAL | PORT/DEVICE/BUILD_TYPE vars + dev:mobile + licenses:generate added; dev:hybrid (container infra pod) open |
| Governance/ADR | PARTIAL | **PASS** | All ADRs carry footprint/licensing/migration sections; deviations recorded |
| Supply chain hygiene | FAIL | PARTIAL | Manifest hygiene done; SBOM/trivy CI jobs still absent |

## Remaining Open Items

1. TLS termination / at-rest encryption for the ledger (P0 architecture
   decision; loopback binding is the current mitigation)
2. syft SBOM + trivy scanning jobs in CI
3. Flutter adaptive navigation shell at 600/840dp breakpoints
4. OTel SDK integration + latency histogram emission at router boundary
   (latency SLOs are defined but unmeasurable until then)
5. Retry with exponential backoff + full jitter on outbound engine calls
6. rstest harness adoption in lazypod-server; drop dead root rstest dep
7. README sections for the server component and Android client
8. GitHub Release creation step in release-mobile.yml (currently
   artifact-only)
9. POPIA/GDPR lawful-basis and retention note covering src_ip/actor fields
   in the audit ledger
10. Audit schema-evolution note (v>1 handling) + retention rationale line;
    security.rst example missing the `v` field
11. `task dev:hybrid` containerized-infra standard

## Verified Stable (no regressions)

Conventional atomic history, email masking, Argon2id parameters, audit chain
integrity + fail-closed gate, redaction goldens, rate-limit lockout, metrics
endpoint, Sphinx portal, podman-first autodetect, em-dash prohibition.
