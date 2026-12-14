pub mod dashboard;
pub(crate) mod dashboard_format;
pub mod details;
pub mod panels;
pub mod popups;
pub mod theme;

use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

use crate::app::{App, EngineView};

/// Centered 3-row band for the too-small notice.
fn centered_message(area: ratatui::prelude::Rect) -> ratatui::prelude::Rect {
    let row = area.height / 2;
    ratatui::prelude::Rect {
        x: area.x,
        y: area.y + row.saturating_sub(1),
        width: area.width,
        height: 3.min(area.height),
    }
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    if area.height < 12 || area.width < 40 {
        // Constitution UX resilience: never render a collapsed layout;
        // tell the operator what is wrong instead.
        let message = Paragraph::new("Terminal too small. Resize to at least 40x12.")
            .style(Style::default().add_modifier(Modifier::BOLD))
            .alignment(ratatui::layout::Alignment::Center);
        let inner = centered_message(area);
        f.render_widget(message, inner);
        return;
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(f.area());

    let active_str = match app.engine_view {
        EngineView::Both => "Both",
        EngineView::Docker => "Docker",
        EngineView::Podman => "Podman",
    };

    let missing_str = {
        let active = app.get_active_engines();
        let mut missing = Vec::new();
        match app.engine_view {
            EngineView::Both => {
                if !active.contains(&"docker".to_string()) {
                    missing.push("Docker");
                }
                if !active.contains(&"podman".to_string()) {
                    missing.push("Podman");
                }
            }
            EngineView::Docker => {
                if !active.contains(&"docker".to_string()) {
                    missing.push("Docker");
                }
            }
            EngineView::Podman => {
                if !active.contains(&"podman".to_string()) {
                    missing.push("Podman");
                }
            }
        }
        if missing.is_empty() {
            String::new()
        } else {
            format!(" (Missing: {})", missing.join(", "))
        }
    };

    let theme = theme::Theme::current();
    let title = format!(
        " Lazypod | Active Engines: {active_str}{missing_str} | Built by PyCentric | '?' for help "
    );
    let title_block = theme.block("", true).title(Span::styled(
        title,
        Style::default()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD),
    ));
    let title_paragraph = Paragraph::new("").block(title_block);
    f.render_widget(title_paragraph, chunks[0]);

    if app.show_dashboard {
        dashboard::draw_dashboard(f, app, chunks[1]);
    } else {
        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(chunks[1]);

        panels::draw_panels(f, app, main_chunks[0]);
        details::draw_details(f, app, main_chunks[1]);
    }

    popups::draw_popups(f, app, f.area());

    // Context-aware status bar with keybind hints + live filter indicator
    let filter_tag = if app.is_filtering {
        format!("  [Filter: /{}_]", app.filter_query)
    } else if !app.filter_query.is_empty() {
        format!("  [Filter: /{} (Esc to clear)]", app.filter_query)
    } else {
        String::new()
    };
    let hints = if app.show_dashboard {
        "[s] Sort  [j/k] Scroll  [Enter/Space] Collapse Pod  [r] Refresh  [b/Esc] Back  [q] Quit"
    } else {
        "[b] Monitor  [/] Filter  [Tab] Panels  [r] Refresh  [E] Engine  [?] Help  [q] Quit"
    };
    let (status, color) = if let Some(msg) = &app.status_message {
        (
            format!("Error: {msg} | PyCentric{filter_tag}  |  {hints}"),
            theme.stopped,
        )
    } else if app.is_pulling {
        (
            format!("Status: Pulling... | PyCentric{filter_tag}  |  {hints}"),
            theme.warning,
        )
    } else if app
        .search_image_form
        .as_ref()
        .is_some_and(|form| form.is_searching)
    {
        (
            format!("Status: Searching... | PyCentric{filter_tag}  |  {hints}"),
            theme.warning,
        )
    } else {
        (
            format!("Status: OK | PyCentric{filter_tag}  |  {hints}"),
            theme.muted,
        )
    };

    let status_style = if theme.no_color {
        Style::default().add_modifier(Modifier::DIM)
    } else {
        Style::default().fg(color)
    };
    let status_line = Paragraph::new(Line::from(vec![Span::styled(status, status_style)]));
    f.render_widget(status_line, chunks[2]);
}
