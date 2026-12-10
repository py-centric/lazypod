# lazypod - Persona UX & Production Readiness Gap Backlog

- **Layer / Bucket**: `layer0_foundations` (`L0_foundations`)
- **Routing Tier**: `proprietary` | **External Model**: `openai/gpt-6.2-sol-fast` (`ses_da2b2da80ffdK1AZiy3WoddMVB`)
- **Baseline**: `pc audit` compliant=`False` | tests passed=`True`

## ENG-LAZYPOD-001: Resolve gitleaks historical commit findings (owner scrub + token rotation) [P0] [BLOCKED]

- **Priority**: `P0` | **Size**: `2 SP` | **Labels**: `client`, `dev`, `ai:human-only`
- **Location**: `.git:history`
- **Description**: gitleaks flagged findings in repository history or legacy artifacts; automated agents must not rewrite shared git history.
- **Rationale**: GL-02 requires zero secret exposure and owner-controlled token rotation.
- **Acceptance Criteria**:
  - Owner reviews flagged commits and rotates any live credentials.
  - Owner runs git history scrub or records verified .gitleaksignore.
- **Tea Verification Snippet**:
  ```tea
  GET /health -> 200
  ```

## ENG-LAZYPOD-002: Resolve historical secret scan finding [P1] [OPEN]

- **Priority**: `P1` | **Size**: `3 SP` | **Labels**: `AI`, `ai:autonomous`
- **Location**: `.github/workflows/supply-chain.yml:49`
- **Description**: The supplied baseline reports a historical Gitleaks finding. The supply-chain workflow scans vulnerabilities only.
- **Rationale**: SA enterprise security and public-sector SCM need evidence that historical credential exposure was assessed and new leaks are blocked.
- **Acceptance Criteria**:
  - Record a redacted disposition for the finding and revoke or rotate the credential if confirmed real.
  - Make history-aware secret scanning a blocking CI check and retain its redacted result for the reviewed revision.
- **Tea Verification Snippet**:
  ```tea
  History secret scan -> exit 0 after verified disposition
  ```

## ENG-LAZYPOD-003: Clear the blocking Clippy gate [P1] [OPEN]

- **Priority**: `P1` | **Size**: `3 SP` | **Labels**: `AI`, `ai:autonomous`
- **Location**: `.github/workflows/quality.yml:37`
- **Description**: The baseline reports 11 Clippy warnings. CI treats warnings as errors, so passing tests do not clear the quality gate.
- **Rationale**: SA public-sector SCM needs reproducible evidence that the reviewed revision passes both lint and test gates.
- **Acceptance Criteria**:
  - Resolve all reported warnings without weakening the workspace lint policy.
  - Record passing Clippy and existing test results for the same revision.
- **Tea Verification Snippet**:
  ```tea
  cargo clippy --workspace --all-targets -- -D warnings -W clippy::pedantic -> exit 0
  ```

## ENG-LAZYPOD-004: Report incomplete engine inventory [P1] [OPEN]

- **Priority**: `P1` | **Size**: `5 SP` | **Labels**: `AI`, `ai:autonomous`
- **Location**: `crates/lazypod-core/src/engine/list.rs:63`
- **Description**: List operations can discard one engine's failure when another engine succeeds. The snapshot also returns success when every category fails.
- **Rationale**: Enterprise operators and SME owners need to tell an empty inventory from an incomplete or unavailable one before acting.
- **Acceptance Criteria**:
  - Preserve healthy results and identify the failed engine and resource category in snapshot partial errors.
  - Return an unavailable result when no supported inventory query succeeds, while preserving success for a healthy empty engine.
- **Tea Verification Snippet**:
  ```tea
  GET /api/v1/snapshot with one engine down -> 200 with healthy items and an engine-specific partial error
  ```

## UX-LAZYPOD-001: Correct Android onboarding guidance [P2] [OPEN]

- **Priority**: `P2` | **Size**: `2 SP` | **Labels**: `AI`, `ai:autonomous`
- **Location**: `docs/project/MIGRATION_PLAN.md:95`
- **Description**: The rollout guide tells users to install a signed Android APK even though the Flutter client was removed. The README and release workflow still point to the retired client.
- **Rationale**: An SME owner on a 390px budget Android phone and a metered connection needs to know before downloading whether a supported mobile client exists.
- **Acceptance Criteria**:
  - State that Android is unsupported in the README and rollout guide, remove the APK pairing steps, and link to the supported client setup.
  - Retire the release workflow that targets the removed mobile directory.
- **Tea Verification Snippet**:
  ```tea
  First-run Android docs -> support status and supported client link before any download
  ```

## UX-LAZYPOD-002: Make first-run readiness actionable [P1] [OPEN]

- **Priority**: `P1` | **Size**: `3 SP` | **Labels**: `AI`, `ai:autonomous`
- **Location**: `crates/lazypod-server/src/routes/health.rs:109`
- **Description**: Readiness checks whether an engine binary is on PATH. It can report ready when Docker is installed but its daemon is stopped or inaccessible to the service user.
- **Rationale**: The Customer Simulator needs a failed first-run check to point to the next recovery step before attempting an authenticated inventory read.
- **Acceptance Criteria**:
  - Use a bounded read-only engine probe and report not ready when no configured engine responds.
  - Document how to verify readiness and recover from a missing binary, a stopped daemon, or insufficient service-user permissions.
- **Tea Verification Snippet**:
  ```tea
  GET /health/readiness with Docker installed but stopped -> 503 with engine recovery guidance
  ```
