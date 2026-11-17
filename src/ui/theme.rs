// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! PyCentric Obsidian Dark TUI theme with automatic `NO_COLOR=1` fallback.

use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
    widgets::{Block, BorderType, Borders},
};

/// Semantic color tokens for the Lazypod TUI.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub no_color: bool,
    pub border: Color,
    pub border_active: Color,
    pub accent: Color,
    pub running: Color,
    pub stopped: Color,
    pub warning: Color,
    pub pod: Color,
    pub text: Color,
    pub muted: Color,
    pub highlight_bg: Color,
    pub docker: Color,
    pub podman: Color,
}

impl Theme {
    /// Resolve the active theme, honoring `NO_COLOR` if set.
    #[must_use]
    pub fn current() -> Self {
        let no_color = std::env::var_os("NO_COLOR").is_some();
        if no_color {
            Self {
                no_color: true,
                border: Color::Reset,
                border_active: Color::Reset,
                accent: Color::Reset,
                running: Color::Reset,
                stopped: Color::Reset,
                warning: Color::Reset,
                pod: Color::Reset,
                text: Color::Reset,
                muted: Color::Reset,
                highlight_bg: Color::Reset,
                docker: Color::Reset,
                podman: Color::Reset,
            }
        } else {
            // PyCentric Obsidian Dark palette
            Self {
                no_color: false,
                border: Color::Rgb(51, 65, 85),
                border_active: Color::Rgb(56, 189, 248),
                accent: Color::Rgb(56, 189, 248),
                running: Color::Rgb(52, 211, 153),
                stopped: Color::Rgb(248, 113, 113),
                warning: Color::Rgb(251, 191, 36),
                pod: Color::Rgb(167, 139, 250),
                text: Color::Rgb(226, 232, 240),
                muted: Color::Rgb(148, 163, 184),
                highlight_bg: Color::Rgb(30, 41, 59),
                docker: Color::Rgb(59, 130, 246),
                podman: Color::Rgb(192, 132, 252),
            }
        }
    }

    /// Rounded block with active-panel border highlighting.
    #[must_use]
    pub fn block<'a>(&self, title: impl Into<String>, active: bool) -> Block<'a> {
        let border_style = if active {
            Style::default()
                .fg(self.border_active)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(self.border)
        };
        let title_style = if active {
            Style::default()
                .fg(self.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(self.muted)
        };
        Block::default()
            .title(Span::styled(title.into(), title_style))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(border_style)
    }

    /// Selected list/table row highlight style.
    #[must_use]
    pub fn highlight_style(&self) -> Style {
        if self.no_color {
            Style::default().add_modifier(Modifier::REVERSED)
        } else {
            Style::default()
                .bg(self.highlight_bg)
                .fg(self.text)
                .add_modifier(Modifier::BOLD)
        }
    }

    /// Color-code a percentage metric (`<60%` green, `60-85%` amber, `>=85%` coral).
    #[must_use]
    pub fn usage_color(&self, pct: f64) -> Color {
        if self.no_color {
            Color::Reset
        } else if pct >= 85.0 {
            self.stopped
        } else if pct >= 60.0 {
            self.warning
        } else {
            self.running
        }
    }

    /// Color-code a container/pod status string.
    #[must_use]
    pub fn status_color(&self, status: &str) -> Color {
        if self.no_color {
            return Color::Reset;
        }
        let lower = status.to_ascii_lowercase();
        if lower.contains("run") || lower.contains("up") {
            self.running
        } else if lower.contains("degrad") || lower.contains("paus") {
            self.warning
        } else if lower.contains("exit") || lower.contains("stop") || lower.contains("dead") {
            self.stopped
        } else {
            self.muted
        }
    }

    /// Styled `[D]` or `[P]` engine badge.
    #[must_use]
    pub fn engine_badge(&self, engine: &str) -> Span<'static> {
        let (label, color) = if engine == "docker" {
            ("[D] ", self.docker)
        } else {
            ("[P] ", self.podman)
        };
        Span::styled(
            label,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_color_thresholds_work() {
        let theme = Theme {
            no_color: false,
            border: Color::Gray,
            border_active: Color::Cyan,
            accent: Color::Cyan,
            running: Color::Green,
            stopped: Color::Red,
            warning: Color::Yellow,
            pod: Color::Magenta,
            text: Color::White,
            muted: Color::DarkGray,
            highlight_bg: Color::Blue,
            docker: Color::Blue,
            podman: Color::Magenta,
        };
        assert_eq!(theme.usage_color(10.0), Color::Green);
        assert_eq!(theme.usage_color(70.0), Color::Yellow);
        assert_eq!(theme.usage_color(95.0), Color::Red);
        assert_eq!(theme.status_color("running"), Color::Green);
        assert_eq!(theme.status_color("Exited (0)"), Color::Red);
    }
}
