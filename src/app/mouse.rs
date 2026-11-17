use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Constraint, Direction, Layout, Rect};

use crate::app::dispatcher;
use crate::app::{App, Tab};

/// Central mouse event handler.
pub fn handle_mouse(app: &mut App, mouse: MouseEvent) {
    if app.show_confirmation || app.create_container_form.is_some() || app.create_pod_form.is_some()
    {
        return;
    }

    match mouse.kind {
        MouseEventKind::ScrollDown => handle_scroll_down(app),
        MouseEventKind::ScrollUp => handle_scroll_up(app),
        MouseEventKind::Down(MouseButton::Left) => handle_click(app, mouse.column, mouse.row),
        _ => {}
    }
}

#[allow(clippy::cast_possible_truncation)]
fn handle_scroll_down(app: &mut App) {
    if app.inspect_popup.is_some() {
        let total_lines = app
            .inspect_popup
            .as_ref()
            .map_or(0, |s| s.lines().count() as u16);
        let max_scroll = total_lines.saturating_sub(1);
        if app.inspect_scroll < max_scroll {
            app.inspect_scroll += 1;
        }
        return;
    }

    if app.show_dashboard {
        let max = crate::app::input::navigation::dashboard_row_count(app).saturating_sub(1);
        if app.dashboard_scroll < max {
            app.dashboard_scroll += 1;
        }
        return;
    }

    if app.logs_focused {
        if let Some(selected) = app.logs_state.selected() {
            if selected < app.container_logs.len().saturating_sub(1) {
                app.logs_state.select(Some(selected + 1));
            }
        }
        return;
    }

    let max = app.get_list_len_for_tab(&app.active_tab).saturating_sub(1);
    if app.selected_index < max {
        app.selected_index += 1;
        dispatcher::trigger_fetch_logs(app);
    }
}

fn handle_scroll_up(app: &mut App) {
    if app.inspect_popup.is_some() {
        app.inspect_scroll = app.inspect_scroll.saturating_sub(1);
        return;
    }

    if app.show_dashboard {
        app.dashboard_scroll = app.dashboard_scroll.saturating_sub(1);
        return;
    }

    if app.logs_focused {
        if let Some(selected) = app.logs_state.selected() {
            if selected > 0 {
                app.logs_state.select(Some(selected - 1));
            }
        }
        return;
    }

    if app.selected_index > 0 {
        app.selected_index -= 1;
        dispatcher::trigger_fetch_logs(app);
    }
}

fn handle_click(app: &mut App, click_x: u16, click_y: u16) {
    if app.inspect_popup.is_some() {
        return;
    }

    if let Ok((cols, rows)) = crossterm::terminal::size() {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(Rect {
                x: 0,
                y: 0,
                width: cols,
                height: rows,
            });

        if app.show_dashboard {
            handle_dashboard_click(app, chunks[1], click_x, click_y);
            return;
        }

        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(chunks[1]);

        let panel_chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(17),
                Constraint::Percentage(17),
                Constraint::Percentage(17),
                Constraint::Percentage(17),
                Constraint::Percentage(16),
                Constraint::Percentage(16),
            ])
            .split(main_chunks[0]);

        // If clicked in the right panel (details/logs)
        if click_x >= main_chunks[1].x
            && click_x < main_chunks[1].x + main_chunks[1].width
            && click_y >= main_chunks[1].y
            && click_y < main_chunks[1].y + main_chunks[1].height
        {
            if matches!(app.active_tab, Tab::Running | Tab::Stopped | Tab::Pods) {
                app.logs_focused = true;
                if !app.container_logs.is_empty() && app.logs_state.selected().is_none() {
                    app.logs_state
                        .select(Some(app.container_logs.len().saturating_sub(1)));
                }
            }
        }
        // If clicked in the left panel
        else if click_x >= main_chunks[0].x
            && click_x < main_chunks[0].x + main_chunks[0].width
            && click_y >= main_chunks[0].y
            && click_y < main_chunks[0].y + main_chunks[0].height
        {
            app.logs_focused = false;
            app.logs_state.select(None);

            let panel_tab_map = [
                (0usize, Tab::Running),
                (1, Tab::Stopped),
                (2, Tab::Images),
                (3, Tab::Volumes),
                (4, Tab::Networks),
                (5, Tab::Pods),
            ];

            for (idx, tab) in &panel_tab_map {
                if click_y >= panel_chunks[*idx].y
                    && click_y < panel_chunks[*idx].y + panel_chunks[*idx].height
                {
                    app.save_current_index();
                    app.active_tab = tab.clone();
                    let list_offset = panel_chunks[*idx].y + 1; // account for border
                    let raw_idx = click_y.saturating_sub(list_offset) as usize;
                    let max = app.get_list_len_for_tab(&app.active_tab).saturating_sub(1);
                    app.selected_index = std::cmp::min(raw_idx, max);
                    app.load_current_index();
                    break;
                }
            }
            dispatcher::trigger_fetch_logs(app);
        }
    }
}

fn handle_dashboard_click(app: &mut App, body_area: Rect, click_x: u16, click_y: u16) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(8), Constraint::Min(8)])
        .split(body_area);
    let table_area = rows[1];
    let header_y = table_area.y.saturating_add(1);
    let data_start_y = table_area.y.saturating_add(2);

    if click_y == header_y && click_x > table_area.x && click_x < table_area.x + table_area.width {
        let inner_header = Rect {
            x: table_area.x.saturating_add(1),
            y: header_y,
            width: table_area.width.saturating_sub(2),
            height: 1,
        };
        let col_rects = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(crate::ui::dashboard::DASHBOARD_COL_WIDTHS)
            .split(inner_header);
        let cols = [
            crate::app::DashboardSort::Name,
            crate::app::DashboardSort::Status,
            crate::app::DashboardSort::Cpu,
            crate::app::DashboardSort::Memory,
            crate::app::DashboardSort::Network,
            crate::app::DashboardSort::Block,
            crate::app::DashboardSort::Pids,
            crate::app::DashboardSort::Volumes,
        ];
        for (idx, rect) in col_rects.iter().enumerate() {
            if click_x >= rect.x && click_x < rect.x + rect.width {
                if let Some(&sort_col) = cols.get(idx) {
                    app.set_or_toggle_dashboard_sort(sort_col);
                }
                return;
            }
        }
        return;
    }

    if click_x >= table_area.x
        && click_x < table_area.x + table_area.width
        && click_y >= data_start_y
        && click_y < table_area.y + table_area.height.saturating_sub(1)
    {
        let clicked_row = (click_y - data_start_y) as usize;
        let max = crate::app::input::navigation::dashboard_row_count(app).saturating_sub(1);
        if clicked_row <= max {
            let was_selected = app.dashboard_scroll == clicked_row;
            app.dashboard_scroll = clicked_row;
            if was_selected || click_x <= table_area.x + 5 {
                if let Some(pod_id) = crate::app::input::navigation::selected_dashboard_pod_id(app)
                {
                    if !app.collapsed_pods.remove(&pod_id) {
                        app.collapsed_pods.insert(pod_id);
                    }
                }
            }
        }
    }
}
