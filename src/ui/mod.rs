pub mod details;
pub mod panels;
pub mod popups;

use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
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
    let area = f.size();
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
        .split(f.size());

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

    let title = format!(
        " Lazypod | Active Engines: {active_str}{missing_str} | Built by PyCentric | '?' for help "
    );
    let title_block = Block::default().borders(Borders::ALL).style(
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    );
    let title_paragraph = Paragraph::new(title).block(title_block);
    f.render_widget(title_paragraph, chunks[0]);

    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(chunks[1]);

    panels::draw_panels(f, app, main_chunks[0]);
    details::draw_details(f, app, main_chunks[1]);

    popups::draw_popups(f, app, f.size());

    // Status bar
    let (status, color) = if let Some(msg) = &app.status_message {
        (format!("Error: {msg}"), Color::Red)
    } else if app.is_pulling {
        (
            "Status: Pulling... | PyCentric".to_string(),
            Color::DarkGray,
        )
    } else if let Some(form) = &app.search_image_form {
        if form.is_searching {
            (
                "Status: Searching... | PyCentric".to_string(),
                Color::DarkGray,
            )
        } else {
            ("Status: OK | PyCentric".to_string(), Color::DarkGray)
        }
    } else {
        ("Status: OK | PyCentric".to_string(), Color::DarkGray)
    };

    let status_line = Paragraph::new(Line::from(vec![Span::styled(
        status,
        Style::default().fg(color),
    )]));
    f.render_widget(status_line, chunks[2]);
}
