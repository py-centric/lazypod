#!/usr/bin/env bash
# Conventional Commit subject validator for commit-msg.
#
# Policy (PyCentric constitution, closed type vocabulary):
#     ^(feat|fix|docs|refactor|test|chore)(\(.+\))?: <summary>
#
# Usage: conventional-commit-subject.sh <commit-msg-file>

set -euo pipefail

msg_file="${1:?usage: conventional-commit-subject.sh <commit-msg-file>}"

if [ ! -f "$msg_file" ]; then
    echo "ERROR: commit message file not found: $msg_file" >&2
    exit 1
fi

subject="$(head -n 1 "$msg_file")"

pattern='^(feat|fix|docs|refactor|test|chore)(\(.+\))?: '

if [[ "$subject" =~ $pattern ]]; then
    exit 0
fi

{
    echo "ERROR: commit subject violates the Conventional Commits policy:"
    echo "    $subject"
    echo "Required format: ^(feat|fix|docs|refactor|test|chore)(\\(.+\\))?: <summary>"
    echo "Allowed types: feat, fix, docs, refactor, test, chore."
} >&2

exit 1
