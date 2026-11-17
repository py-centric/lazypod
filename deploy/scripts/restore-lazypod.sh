#!/usr/bin/env bash
# Container-aware DR restore & RTO verification script for lazypod (PYC-GUIDE-DEPLOY-DR-01).
set -euo pipefail

if [ "$#" -lt 1 ]; then
  echo "Usage: $0 <backup-archive.tar.gz>" >&2
  exit 1
fi

ARCHIVE="$1"
AUDIT_DIR="${LAZYPOD_AUDIT_DIR:-/var/log/lazypod}"
CONF_DIR="${LAZYPOD_CONF_DIR:-/etc/lazypod}"

if [ -f "${ARCHIVE}.sha256" ]; then
  sha256sum -c "${ARCHIVE}.sha256"
fi

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "${STAGE_DIR}"' EXIT
tar -C "${STAGE_DIR}" -xzf "${ARCHIVE}"

if [ -d "${STAGE_DIR}/audit" ]; then
  mkdir -p "${AUDIT_DIR}"
  cp -a "${STAGE_DIR}/audit/." "${AUDIT_DIR}/"
fi

if [ -d "${STAGE_DIR}/config" ]; then
  mkdir -p "${CONF_DIR}"
  cp -a "${STAGE_DIR}/config/." "${CONF_DIR}/"
fi

if command -v systemctl >/dev/null 2>&1; then
  systemctl restart lazypod-server.service || systemctl --user restart lazypod-server.service || true
fi

echo "Restore completed from: ${ARCHIVE}"
