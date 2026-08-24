#!/usr/bin/env python3
"""Generate the exact-pin dependency license inventory.

For every workspace member this script queries ``cargo license``
(cargo-license) for direct dependency license metadata, then pins each
row to the exact version recorded in Cargo.lock, the single source of
truth for released artifacts. The output is a Markdown table included
by docs/dependencies.rst via an ``.. include::`` directive, replacing
the drift-prone hand-maintained loose pins.

Regenerate after any manifest or lockfile change:

    task licenses:generate
"""

from __future__ import annotations

import json
import subprocess
import sys
import tomllib
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]

# Workspace member relative directory -> short label used in the report.
MEMBERS = {
    ".": "tui",
    "crates/lazypod-core": "core",
    "crates/lazypod-server": "server",
}

# First-party crates never appear in the third-party inventory.
INTERNAL_CRATES = {"lazypod", "lazypod-core", "lazypod-server"}

HEADER = (
    "<!-- GENERATED FILE: regenerate with `task licenses:generate`; do not edit.\n"
    "     Versions are exact pins resolved from Cargo.lock. -->\n"
)


def manifest_dep_names(member_dir: Path) -> tuple[set[str], set[str]]:
    """Return (normal, dev) direct dependency names for one member."""
    manifest = tomllib.loads((member_dir / "Cargo.toml").read_text(encoding="utf-8"))
    normal = set(manifest.get("dependencies", {}))
    dev = set(manifest.get("dev-dependencies", {}))
    return normal, dev


def license_rows(member_dir: Path) -> dict[str, dict[str, object]]:
    """Query cargo-license JSON for one member's direct dependencies."""
    proc = subprocess.run(
        [
            "cargo",
            "license",
            "--direct-deps-only",
            "--json",
            "--manifest-path",
            str(member_dir / "Cargo.toml"),
        ],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    return {row["name"]: row for row in json.loads(proc.stdout)}  # type: ignore[index]


def lock_versions() -> dict[str, str]:
    """Map package name to its exact pinned version from Cargo.lock."""
    lock = tomllib.loads((REPO_ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    versions: dict[str, str] = {}
    for package in lock.get("package", []):
        versions[package["name"]] = package["version"]
    return versions


def sanitize(text: str) -> str:
    """Enforce the zero em/en dash typography gate on generated text."""
    return text.replace("\u2014", "-").replace("\u2013", "-")


def main() -> int:
    normal_usage: dict[str, set[str]] = {}
    dev_usage: dict[str, set[str]] = {}
    licenses: dict[str, str] = {}

    for rel, kind in MEMBERS.items():
        member_dir = REPO_ROOT / rel
        normal, dev = manifest_dep_names(member_dir)
        for name, row in license_rows(member_dir).items():
            if name in INTERNAL_CRATES:
                continue
            if name in normal:
                normal_usage.setdefault(name, set()).add(kind)
                licenses[name] = str(row.get("license") or "SEE LICENSE FILE")
            elif name in dev:
                dev_usage.setdefault(name, set()).add(kind)
                licenses[name] = str(row.get("license") or "SEE LICENSE FILE")

    locks = lock_versions()

    lines: list[str] = [HEADER, ""]
    lines.append("| Crate | Version (Cargo.lock) | License | Used By |")
    lines.append("| ----- | -------------------- | ------- | ------- |")
    for name in sorted(set(normal_usage) | set(dev_usage)):
        marks = sorted(
            f"{kind} (dev)" for kind in dev_usage.get(name, set())
        ) + sorted(f"{kind}" for kind in normal_usage.get(name, set()))
        version = locks.get(name, "unknown")
        lines.append(
            f"| `{name}` | `{version}` | {sanitize(licenses[name])} | {', '.join(marks)} |"
        )
    lines.append("")

    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
