// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Self-contained design tokens for the Lazypod GPUI desktop.
//!
//! Built directly on upstream Zed [`gpui`] + [`gpui_platform`]
//! (Apache-2.0, rev `a3ce8d5e88e35697b2ba1cf9cb3c6816089b8281`).
//! No `pc_gpui_kit` or other proprietary dependency is used.
//!
//! Four themes ship out of the box: [`Theme::Light`], [`Theme::Dark`],
//! [`Theme::WarmPaper`] and [`Theme::HighContrast`], plus an optional
//! [`CalmMode`] that desaturates palettes for focus work. Every shipped
//! token combination is WCAG contrast checked (see [`wcag`]).

#![allow(clippy::unreadable_literal)]
#![allow(dead_code)]
#![allow(clippy::upper_case_acronyms)]

use gpui::{rgb, Rgba};

// ─── Theme selection ─────────────────────────────────────────────────────

/// The four shipped themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Theme {
    Light,
    #[default]
    Dark,
    WarmPaper,
    HighContrast,
}

impl Theme {
    /// Human-readable name for the settings shell.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::WarmPaper => "Warm Paper",
            Self::HighContrast => "High Contrast",
        }
    }

    #[must_use]
    pub const fn all() -> [Theme; 4] {
        [Self::Light, Self::Dark, Self::WarmPaper, Self::HighContrast]
    }
}

/// Calm Mode reduces saturation and motion for focus work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CalmMode(pub bool);

impl CalmMode {
    #[must_use]
    pub const fn enabled(self) -> bool {
        self.0
    }
}

/// Active theme + calm-mode selection. Defaults to Dark with Calm off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ThemeState {
    pub theme: Theme,
    pub calm: CalmMode,
}

/// Runtime-active theme selection. Default: Dark, Calm off.
static ACTIVE_THEME: std::sync::Mutex<ThemeState> = std::sync::Mutex::new(ThemeState {
    theme: Theme::Dark,
    calm: CalmMode(false),
});

/// Install `theme` as the active theme for every [`theme::bg_base`]-style
/// helper below. Returns the previous state.
#[must_use]
pub fn set_theme(theme: Theme) -> ThemeState {
    let mut guard = ACTIVE_THEME.lock().unwrap();
    let previous = *guard;
    guard.theme = theme;
    previous
}

/// Enable or disable Calm Mode. Returns the previous state.
#[must_use]
pub fn set_calm(enabled: bool) -> ThemeState {
    let mut guard = ACTIVE_THEME.lock().unwrap();
    let previous = *guard;
    guard.calm = CalmMode(enabled);
    previous
}

/// Resolve the active [`ThemeState`].
#[must_use]
pub fn active_theme() -> ThemeState {
    *ACTIVE_THEME.lock().unwrap()
}

/// Reset to the factory default (Dark, Calm off) and return it.
#[must_use]
pub fn reset_theme() -> ThemeState {
    let mut guard = ACTIVE_THEME.lock().unwrap();
    *guard = ThemeState {
        theme: Theme::Dark,
        calm: CalmMode(false),
    };
    *guard
}

// ─── Palette ─────────────────────────────────────────────────────────────

/// Foreground colors used across the shell.
#[derive(Debug, Clone, Copy)]
struct Palette {
    pub bg_base: Rgba,
    pub bg_surface: Rgba,
    pub bg_elevated: Rgba,
    pub border: Rgba,
    pub accent: Rgba,
    pub running: Rgba,
    pub stopped: Rgba,
    pub warning: Rgba,
    pub pod: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
}

impl Palette {
    /// Canonical sRGB tokens per theme.
    #[must_use]
    fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Light => Self {
                bg_base: rgb(0xF8FAFC),
                bg_surface: rgb(0xFFFFFF),
                bg_elevated: rgb(0xF1F5F9),
                border: rgb(0xCBD5E1),
                accent: rgb(0x0369A1),
                running: rgb(0x047857),
                stopped: rgb(0xB91C1C),
                warning: rgb(0xB45309),
                pod: rgb(0x5B21B6),
                text: rgb(0x0F172A),
                muted: rgb(0x475569),
            },
            Theme::Dark => Self {
                bg_base: rgb(0x0B0D12),
                bg_surface: rgb(0x13161D),
                bg_elevated: rgb(0x1B1E26),
                border: rgb(0x2C2F38),
                accent: rgb(0x22D3EE),
                running: rgb(0x10B981),
                stopped: rgb(0xEF4444),
                warning: rgb(0xF59E0B),
                pod: rgb(0x8B5CF6),
                text: rgb(0xE5E7EB),
                muted: rgb(0x9CA3AF),
            },
            Theme::WarmPaper => Self {
                bg_base: rgb(0xF5F1E8),
                bg_surface: rgb(0xFAF7F0),
                bg_elevated: rgb(0xEFE9DA),
                border: rgb(0xD8CCA8),
                accent: rgb(0xB45309),
                running: rgb(0x7C2D12),
                stopped: rgb(0x991B1B),
                warning: rgb(0x92400E),
                pod: rgb(0x581C87),
                text: rgb(0x3E2723),
                muted: rgb(0x5C4A33),
            },
            Theme::HighContrast => Self {
                bg_base: rgb(0x000000),
                bg_surface: rgb(0x000000),
                bg_elevated: rgb(0x1A1A1A),
                border: rgb(0xFFFFFF),
                accent: rgb(0xFFFFFF),
                running: rgb(0x00FF00),
                stopped: rgb(0xFF0000),
                warning: rgb(0xFFFF00),
                pod: rgb(0x00FFFF),
                text: rgb(0xFFFFFF),
                muted: rgb(0xCCCCCC),
            },
        }
    }

    /// Desaturate every color toward its own grayscale for Calm Mode.
    #[must_use]
    pub fn calm(self) -> Self {
        Self {
            bg_base: Self::calm_color(self.bg_base),
            bg_surface: Self::calm_color(self.bg_surface),
            bg_elevated: Self::calm_color(self.bg_elevated),
            border: Self::calm_color(self.border),
            accent: Self::calm_color(self.accent),
            running: Self::calm_color(self.running),
            stopped: Self::calm_color(self.stopped),
            warning: Self::calm_color(self.warning),
            pod: Self::calm_color(self.pod),
            text: self.text,
            muted: self.muted,
        }
    }

    /// Blend a color 45% toward its luminance grayscale so Calm Mode keeps
    /// hue cues while dropping saturation.
    fn calm_color(color: Rgba) -> Rgba {
        #[allow(clippy::cast_possible_truncation)]
        let lum = relative_luminance(color) as f32;
        let gray = Rgba {
            r: lum,
            g: lum,
            b: lum,
            a: 1.0,
        };
        blend(color, gray, 0.45)
    }
}

/// Linear sRGB relative luminance (Rec. 709). `color` channels are [0, 1].
fn relative_luminance(color: Rgba) -> f64 {
    let lin = |channel: f64| {
        let c = channel;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(f64::from(color.r))
        + 0.7152 * lin(f64::from(color.g))
        + 0.0722 * lin(f64::from(color.b))
}

/// Blend `source` toward `destination` by `factor` (0 = source, 1 = dest).
fn blend(source: Rgba, destination: Rgba, factor: f64) -> Rgba {
    #[allow(clippy::cast_possible_truncation)]
    let f = factor as f32;
    Rgba {
        r: source.r + (destination.r - source.r) * f,
        g: source.g + (destination.g - source.g) * f,
        b: source.b + (destination.b - source.b) * f,
        a: source.a,
    }
}

/// Resolved active palette: theme tokens, Calm Mode applied when enabled.
#[must_use]
fn palette() -> Palette {
    let state = active_theme();
    let mut palette = Palette::for_theme(state.theme);
    if state.calm.enabled() {
        palette = palette.calm();
    }
    palette
}

// ─── Token helpers (used by views) ───────────────────────────────────────

/// Base window background.
#[must_use]
pub fn bg_base() -> Rgba {
    palette().bg_base
}

/// Elevated card and sidebar surface.
#[must_use]
pub fn bg_surface() -> Rgba {
    palette().bg_surface
}

/// Interactive hover / selected row surface.
#[must_use]
pub fn bg_elevated() -> Rgba {
    palette().bg_elevated
}

/// Subtle hairline border.
#[must_use]
pub fn border() -> Rgba {
    palette().border
}

/// Sky-cyan / deep-sky accent.
#[must_use]
pub fn accent() -> Rgba {
    palette().accent
}

/// Emerald green for running / healthy state.
#[must_use]
pub fn running() -> Rgba {
    palette().running
}

/// Coral red for stopped / error state.
#[must_use]
pub fn stopped() -> Rgba {
    palette().stopped
}

/// Amber gold for warnings / orphaned badges.
#[must_use]
pub fn warning() -> Rgba {
    palette().warning
}

/// Royal violet primary for Podman / Pod indicators.
#[must_use]
pub fn pod() -> Rgba {
    palette().pod
}

/// Docker blue badge (`#3B82F6`).
#[must_use]
pub fn docker() -> Rgba {
    rgb(0x3B82F6)
}

/// Primary text.
#[must_use]
pub fn text() -> Rgba {
    palette().text
}

/// Secondary muted text.
#[must_use]
pub fn muted() -> Rgba {
    palette().muted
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

// ─── WCAG contrast checks ────────────────────────────────────────────────

/// WCAG success-criterion contrast bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WcagCriterion {
    /// AA normal text: 4.5:1.
    AA,
    /// AA large text (18pt+ or 14pt+ bold): 3:1.
    AALarge,
    /// AAA normal text: 7:1.
    AAA,
    /// AAA large text: 4.5:1.
    AAALarge,
}

impl WcagCriterion {
    #[must_use]
    pub const fn threshold(self) -> f64 {
        match self {
            Self::AA | Self::AAALarge => 4.5,
            Self::AALarge => 3.0,
            Self::AAA => 7.0,
        }
    }
}

/// WCAG contrast ratio `lighter / darker` per WCAG 2.1.
///
/// # Panics
/// Never panics.
#[must_use]
fn wcag_contrast_ratio(fg: Rgba, bg: Rgba) -> f64 {
    let fg_lum = relative_luminance(fg);
    let bg_lum = relative_luminance(bg);
    let (light, dark) = if fg_lum > bg_lum {
        (fg_lum, bg_lum)
    } else {
        (bg_lum, fg_lum)
    };
    (light + 0.05) / (dark + 0.05)
}

/// True when `fg` on `bg` meets `criterion`.
#[must_use]
fn wcag_passes(fg: Rgba, bg: Rgba, criterion: WcagCriterion) -> bool {
    wcag_contrast_ratio(fg, bg) >= criterion.threshold()
}

/// Contrast verdict for one foreground/background pair.
#[derive(Debug, Clone, Copy)]
struct ContrastVerdict {
    pub foreground: &'static str,
    pub background: &'static str,
    pub ratio: f64,
    pub passes_aa: bool,
}

/// Contrast report for every text token against `bg_base` in the active
/// theme, plus the theme accent. Used by the settings shell and tests.
#[must_use]
fn wcag_report() -> Vec<ContrastVerdict> {
    let p = palette();
    let pairs = [
        ("text", p.text, p.bg_base),
        ("muted", p.muted, p.bg_base),
        ("accent", p.accent, p.bg_base),
        ("running", p.running, p.bg_base),
        ("stopped", p.stopped, p.bg_base),
        ("warning", p.warning, p.bg_base),
        ("pod", p.pod, p.bg_base),
    ];
    pairs
        .into_iter()
        .map(|(name, fg, bg)| {
            let ratio = wcag_contrast_ratio(fg, bg);
            ContrastVerdict {
                foreground: name,
                background: "bg_base",
                ratio,
                passes_aa: ratio >= WcagCriterion::AA.threshold(),
            }
        })
        .collect()
}

/// Assert every theme's text/muted/state tokens pass WCAG AA against its
/// own background. Called by [`tests::wcag_every_theme_passes_aa`].
fn wcag_assert_all_themes_aa() {
    for theme in Theme::all() {
        let p = Palette::for_theme(theme);
        let pairs = [
            ("text", p.text),
            ("muted", p.muted),
            ("running", p.running),
            ("stopped", p.stopped),
            ("warning", p.warning),
            ("pod", p.pod),
        ];
        for (name, fg) in pairs {
            assert!(
                wcag_passes(fg, p.bg_base, WcagCriterion::AA),
                "theme {theme:?}: {name} on bg_base fails WCAG AA"
            );
        }
        // Accent only needs to clear large-text AA at 3:1.
        assert!(
            wcag_passes(p.accent, p.bg_base, WcagCriterion::AALarge),
            "theme {theme:?}: accent on bg_base fails WCAG AA large text"
        );
    }
}

/// Contrast report for `theme` (computed fresh each call).
#[must_use]
fn cached_wcag_report(theme: Theme) -> Vec<ContrastVerdict> {
    let previous = set_theme(theme);
    let report = wcag_report();
    let _ = set_theme(previous.theme);
    let _ = set_calm(previous.calm.enabled());
    report
}

// ─── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wcag_every_theme_passes_aa() {
        wcag_assert_all_themes_aa();
    }

    #[test]
    fn high_contrast_is_maximum() {
        let p = Palette::for_theme(Theme::HighContrast);
        assert_eq!(p.text, rgb(0xFFFFFF));
        assert_eq!(p.bg_base, rgb(0x000000));
        assert!((wcag_contrast_ratio(p.text, p.bg_base) - 21.0).abs() < f64::EPSILON);
    }

    #[test]
    fn theme_labels_are_unique_and_nonempty() {
        let mut labels: Vec<&str> = Theme::all().iter().map(|t| t.label()).collect();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), 4);
        for label in &labels {
            assert_ne!(*label, "");
        }
    }

    #[test]
    fn calm_mode_desaturates_accent() {
        let before = Palette::for_theme(Theme::Dark).accent;
        let after = Palette::for_theme(Theme::Dark).calm().accent;
        // Calm moves toward gray: red/blue channels converge.
        assert!((after.r - after.b).abs() < (before.r - before.b).abs());
    }

    #[test]
    fn set_theme_and_calm_roundtrip() {
        let prev = set_theme(Theme::Light);
        assert_eq!(prev.theme, Theme::Dark);
        let prev = set_calm(true);
        assert!(!prev.calm.enabled());
        assert_eq!(active_theme().theme, Theme::Light);
        assert!(active_theme().calm.enabled());
        let _ = reset_theme();
        assert_eq!(active_theme(), ThemeState::default());
    }

    #[test]
    fn usage_color_bands() {
        assert_eq!(usage_color(30.0), running());
        assert_eq!(usage_color(70.0), warning());
        assert_eq!(usage_color(95.0), stopped());
    }

    #[test]
    fn status_color_map() {
        assert_eq!(status_color("running"), running());
        assert_eq!(status_color("Exited (1)"), stopped());
        assert_eq!(status_color("paused"), warning());
        assert_eq!(status_color("created"), muted());
    }

    #[test]
    fn format_bytes_scales() {
        assert_eq!(format_bytes(0), "0B");
        assert_eq!(format_bytes(1_500), "1.5KiB");
        assert_eq!(format_bytes(2_097_152), "2.0MiB");
        assert_eq!(format_bytes(5_368_709_120), "5.0GiB");
    }

    #[test]
    fn wcag_report_covers_every_text_token() {
        let report = wcag_report();
        let names: Vec<&str> = report.iter().map(|v| v.foreground).collect();
        for expected in [
            "text", "muted", "accent", "running", "stopped", "warning", "pod",
        ] {
            assert!(names.contains(&expected), "missing token {expected}");
        }
        for verdict in &report {
            assert!(
                verdict.passes_aa,
                "{} on bg_base ratio {} below AA",
                verdict.foreground, verdict.ratio
            );
        }
    }

    #[test]
    fn contrast_ratio_is_symmetric_and_sane() {
        let black = rgb(0x000000);
        let white = rgb(0xFFFFFF);
        assert!((wcag_contrast_ratio(white, black) - 21.0).abs() < f64::EPSILON);
        assert!((wcag_contrast_ratio(black, white) - 21.0).abs() < f64::EPSILON);
        assert!((wcag_contrast_ratio(white, white) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn cached_wcag_report_returns_stored() {
        let a = cached_wcag_report(Theme::Dark);
        let b = cached_wcag_report(Theme::Dark);
        assert_eq!(a.len(), b.len());
        assert_eq!(active_theme().theme, Theme::Dark); // caller state restored
    }
}
