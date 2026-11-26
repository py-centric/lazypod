// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! `PyCentric` Obsidian Dark palette for the GPUI desktop application.

#![allow(clippy::unreadable_literal)]

use gpui::{rgb, Rgba};
use pc_gpui_kit::{PcGpuiTheme, PcThemeMode};

fn kit() -> PcGpuiTheme {
    PcGpuiTheme::from_mode(PcThemeMode::Dark, false)
}

/// Base window background from canonical `pc_gpui_kit` Obsidian Dark tokens.
#[must_use]
pub fn bg_base() -> Rgba {
    kit().canvas
}

/// Elevated card and sidebar surface from `pc_gpui_kit`.
#[must_use]
pub fn bg_surface() -> Rgba {
    kit().surface
}

/// Interactive hover / selected row surface from `pc_gpui_kit`.
#[must_use]
pub fn bg_elevated() -> Rgba {
    kit().surface_alt
}

/// Subtle hairline border from `pc_gpui_kit`.
#[must_use]
pub fn border() -> Rgba {
    kit().border_hairline
}

/// Sky-cyan accent from `pc_gpui_kit`.
#[must_use]
pub fn accent() -> Rgba {
    kit().accent
}

/// Emerald green for running / healthy state from `pc_gpui_kit`.
#[must_use]
pub fn running() -> Rgba {
    kit().ok
}

/// Coral red for stopped / error state from `pc_gpui_kit`.
#[must_use]
pub fn stopped() -> Rgba {
    kit().danger
}

/// Amber gold for warnings / orphaned badges from `pc_gpui_kit`.
#[must_use]
pub fn warning() -> Rgba {
    kit().warn
}

/// Royal violet primary for Podman / Pod indicators from `pc_gpui_kit`.
#[must_use]
pub fn pod() -> Rgba {
    kit().primary
}

/// Docker blue badge (`#3B82F6`).
#[must_use]
pub fn docker() -> Rgba {
    rgb(0x3B82F6)
}

/// Primary text from `pc_gpui_kit`.
#[must_use]
pub fn text() -> Rgba {
    kit().text_primary
}

/// Secondary muted text from `pc_gpui_kit`.
#[must_use]
pub fn muted() -> Rgba {
    kit().text_muted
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
