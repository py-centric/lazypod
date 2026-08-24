#!/usr/bin/env bash
# Em-dash scanner: fail when Unicode em dashes (U+2014) or en dashes
# (U+2013) appear in any staged text file.
#
# PyCentric constitutional typography gate: hyphens (-), colons (:), or
# parentheses are the only sanctioned dash-like separators.
#
# Matching is byte-based under LC_ALL=C (em dash = e2 80 94, en dash =
# e2 80 93) so it works with any grep implementation and never chokes on
# binary content.

set -euo pipefail

EM_DASH=$'\xe2\x80\x94'
EN_DASH=$'\xe2\x80\x93'

status=0

for f in "$@"; do
    # Skip paths deleted in the index (they still arrive via diff lists).
    [ -f "$f" ] || continue

    if LC_ALL=C grep -n -e "$EM_DASH" -e "$EN_DASH" -- "$f"; then
        echo "ERROR: forbidden em/en dash (U+2014 or U+2013) found in: $f" >&2
        status=1
    fi
done

if [ "$status" -ne 0 ]; then
    echo "Replace banned dashes with a hyphen (-), colon (:), or parentheses." >&2
fi

exit "$status"
