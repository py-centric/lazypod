//! Central keyboard routing: dispatches key events to whichever UI
//! surface currently owns focus.

mod forms;
pub(crate) mod navigation;

use crossterm::event::{KeyCode, KeyEvent};

use crate::app::App;

/// Central keyboard event handler.
pub fn handle_key(app: &mut App, key: KeyEvent) {
    // 1. Inspect popup captures keys
    if app.inspect_popup.is_some() {
        navigation::handle_inspect_keys(app, key.code);
        return;
    }

    // 2. Create pod form keys
    if app.create_pod_form.is_some() {
        forms::handle_create_pod_keys(app, key.code);
        return;
    }

    // 3. Help popup keys
    if app.show_help_tooltip {
        if matches!(key.code, KeyCode::Char('?') | KeyCode::Esc | KeyCode::Enter) {
            app.show_help_tooltip = false;
        }
        return;
    }

    // 4. Direct pull form keys
    if app.direct_pull_form.is_some() {
        forms::handle_direct_pull_keys(app, key.code);
        return;
    }

    // 5. Configure registries form keys
    if app.configure_registries_form.is_some() {
        forms::handle_configure_registries_keys(app, key.code);
        return;
    }

    // 6. Exec form keys
    if app.exec_form.is_some() {
        forms::handle_exec_form_keys(app, key.code);
        return;
    }

    // 7. Search image form keys
    if app.search_image_form.is_some() {
        forms::handle_search_image_keys(app, key.code);
        return;
    }

    // 8. Create container form keys
    if app.create_container_form.is_some() {
        forms::handle_create_container_keys(app, key.code);
        return;
    }

    // 8b. Tag image form keys
    if app.tag_image_form.is_some() {
        forms::handle_tag_image_keys(app, key.code);
        return;
    }

    // 9. Confirmation popup keys
    if app.show_confirmation {
        navigation::handle_confirmation_keys(app, key.code);
        return;
    }

    // 9b. Live fuzzy filter input (works in panels, logs, and dashboard)
    if app.is_filtering {
        navigation::handle_filter_keys(app, key.code);
        return;
    }

    // 10. Focused logs navigation keys
    if app.logs_focused {
        navigation::handle_logs_focused_keys(app, key.code);
        return;
    }

    // 10b. Unified btop/btm resource dashboard keys
    if app.show_dashboard {
        navigation::handle_dashboard_keys(app, key.code);
        return;
    }

    // 11. Main application navigation & action keys
    navigation::handle_main_keys(app, key.code);
}
