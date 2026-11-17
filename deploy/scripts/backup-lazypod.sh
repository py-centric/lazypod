#!/usr/bin/env bash
# Container-aware backup script for lazypod state, audit logs, and configuration (PYC-GUIDE-DEPLOY-DR-01).
set -euo pipefail

BACKUP_ROOT="${BACKUP_ROOT:-/var/backups/lazypod}"
TIMESTAMP="$(date -u +%Y%m%dT%H%M%SZ)"
ARCHIVE="${BACKUP_ROOT}/lazypod-backup-${TIMESTAMP}.tar.gz"
AUDIT_DIR="${LAZYPOD_AUDIT_DIR:-/var/log/lazypod}"
CONF_DIR="${LAZYPOD_CONF_DIR:-/etc/lazypod}"

mkdir -p "${BACKUP_ROOT}"
chmod 700 "${BACKUP_ROOT}"

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "${STAGE_DIR}"' EXIT

if [ -d "${AUDIT_DIR}" ]; then
  mkdir -p "${STAGE_DIR}/audit"
  cp -a "${AUDIT_DIR}/." "${STAGE_DIR}/audit/"
fi

if [ -d "${CONF_DIR}" ]; then
  mkdir -p "${STAGE_DIR}/config"
  cp -a "${CONF_DIR}/." "${STAGE_DIR}/config/"
fi

if command -v podman >/dev/null 2>&1 && podman container exists lazypod-server 2>/dev/null; then
  podman inspect lazypod-server > "${STAGE_DIR}/container-inspect.json"
fi

tar -C "${STAGE_DIR}" -czf "${ARCHIVE}" .
sha256sum "${ARCHIVE}" > "${ARCHIVE}.sha256"
echo "Backup written: ${ARCHIVE}"
