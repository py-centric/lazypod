// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! `PyCentric` Obsidian Dark palette for the GPUI desktop application.

#![allow(clippy::unreadable_literal)]

use gpui::{rgb, Rgba};

/// Base window background (`#0B0F19`).
#[must_use]
pub fn bg_base() -> Rgba {
    rgb(0x0B0F19)
}

/// Elevated card and sidebar surface (`#111827`).
#[must_use]
pub fn bg_surface() -> Rgba {
    rgb(0x111827)
}

/// Interactive hover / selected row surface (`#1E293B`).
#[must_use]
pub fn bg_elevated() -> Rgba {
    rgb(0x1E293B)
}

/// Subtle slate border (`#334155`).
#[must_use]
pub fn border() -> Rgba {
    rgb(0x334155)
}

/// Sky-cyan accent (`#38BDF8`).
#[must_use]
pub fn accent() -> Rgba {
    rgb(0x38BDF8)
}

/// Emerald green for running / healthy state (`#34D399`).
#[must_use]
pub fn running() -> Rgba {
    rgb(0x34D399)
}

/// Coral red for stopped / error state (`#F87171`).
#[must_use]
pub fn stopped() -> Rgba {
    rgb(0xF87171)
}

/// Amber gold for warnings / orphaned badges (`#FBBF24`).
#[must_use]
pub fn warning() -> Rgba {
    rgb(0xFBBF24)
}

/// Soft violet for Podman / Pod indicators (`#A78BFA`).
#[must_use]
pub fn pod() -> Rgba {
    rgb(0xA78BFA)
}

/// Docker blue badge (`#3B82F6`).
#[must_use]
pub fn docker() -> Rgba {
    rgb(0x3B82F6)
}

/// Primary slate-200 text (`#E2E8F0`).
#[must_use]
pub fn text() -> Rgba {
    rgb(0xE2E8F0)
}

/// Secondary muted slate-400 text (`#94A3B8`).
#[must_use]
pub fn muted() -> Rgba {
    rgb(0x94A3B8)
}

/// Color-code a percentage metric (`<60%` emerald, `60-85%` amber, `>=85%` coral).
#[must_use]
pub fn usage_color(pct: f64) -> Rgba {
    if pct >= 85.0 {
        stopped()
    } else if pct >= 60.0 {
        warning()
    } else {
        running()
    }
}

/// Color-code a container/pod status string.
#[must_use]
pub fn status_color(status: &str) -> Rgba {
    let lower = status.to_ascii_lowercase();
    if lower.contains("run") || lower.contains("up") {
        running()
    } else if lower.contains("degrad") || lower.contains("paus") {
        warning()
    } else if lower.contains("exit") || lower.contains("stop") || lower.contains("dead") {
        stopped()
    } else {
        muted()
    }
}

/// Case-insensitive fuzzy subsequence matcher (`"pydb"` matches `"pycentric-dev-db-1"`).
#[must_use]
pub fn fuzzy_match(query: &str, text: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return true;
    }
    let mut q_chars = q.chars().flat_map(char::to_lowercase).peekable();
    for ch in text.chars().flat_map(char::to_lowercase) {
        if q_chars.peek() == Some(&ch) {
            q_chars.next();
            if q_chars.peek().is_none() {
                return true;
            }
        }
    }
    q_chars.peek().is_none()
}

/// Format bytes as compact human-readable string (`B`, `KiB`, `MiB`, `GiB`).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.1}GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1}MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1}KiB", b / KIB)
    } else {
        format!("{bytes}B")
    }
}
