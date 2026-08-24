#!/usr/bin/env bash
# scripts/weekly-digest.sh - Lazypod audit ledger weekly digest.
# Usage:    scripts/weekly-digest.sh [audit-dir]
# Env:      AUDIT_LEDGER overrides path (default <dir>/audit.jsonl)
# Exit:     0 clean, 1 sequence gap/duplicate found, 2 environment error.
# Requires: jq, awk. Cron-safe. Pair with the hash-chain verifier
# (`lazypod-server audit-verify`): this digest checks sequence
# continuity only, NOT cryptographic chain integrity.
set -euo pipefail

DIR="${1:-/var/log/lazypod/audit}"
LEDGER="${AUDIT_LEDGER:-${DIR}/audit.jsonl}"

command -v jq >/dev/null || { echo "FATAL: jq not installed" >&2; exit 2; }
command -v awk >/dev/null || { echo "FATAL: awk not installed" >&2; exit 2; }
[ -r "${LEDGER}" ] || { echo "FATAL: unreadable ledger: ${LEDGER}" >&2; exit 2; }

echo "== lazypod weekly audit digest: $(date -u '+%Y-%m-%dT%H:%M:%SZ') =="
echo "ledger: ${LEDGER} (records: $(wc -l <"${LEDGER}"))"

echo "-- per-event-kind counts (descending) --"
jq -r '.event.kind // "KIND_PARSE_ANOMALY"' "${LEDGER}" | sort | uniq -c | sort -rn

echo "-- denied-outcomes table (kind x actor -> count) --"
jq -r 'select(.outcome == "denied") | [.event.kind, .actor] | @tsv' "${LEDGER}" |
	sort | uniq -c | sort -rn |
	awk -F'\t' '{ printf "%-18s %-16s %s\n", $2, $3, $1 }'

echo "-- top denial reasons (best effort) --"
jq -r 'select(.outcome == "denied" and .event.reason != null) | .event.reason' "${LEDGER}" |
	sort | uniq -c | sort -rn | awk 'NR <= 5'

echo "-- distinct src_ip (with hit counts) --"
jq -r '.src_ip' "${LEDGER}" | sort | uniq -c | sort -rn

echo "-- sequence continuity check (nonzero exit on gap) --"
jq -er '.seq | numbers' "${LEDGER}" | awk '
	NR == 1       { start = $1; prev = $1; next }
	$1 != prev + 1 { printf "SEQ GAP: %d -> %d at line %d\n", prev, $1, NR; bad = 1 }
	{ prev = $1 }
	END {
		if (NR == 0) { print "empty ledger: nothing to check"; exit 0 }
		if (bad)     { exit 1 }
		printf "continuous: %d records, seq %d..%d\n", NR, start, prev
	}'
echo "digest complete"
