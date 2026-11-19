//! Navigation and overlay handlers: main view keys, focused logs,
//! inspect popup scrolling, and confirmation prompts.

use crossterm::event::KeyCode;

use crate::app::dispatcher;
use crate::app::forms::{
    ConfigureRegistriesForm, CreateContainerForm, CreatePodForm, DirectPullForm, ExecForm,
    SearchImageForm, TagImageForm,
};
use crate::app::state::PendingAction;
use crate::app::{App, Tab};
use lazypod_core::ResourceAction;

pub(super) fn handle_inspect_keys(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Esc | KeyCode::Char('g' | 'q') => {
            app.inspect_popup = None;
            app.inspect_scroll = 0;
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.inspect_scroll = app.inspect_scroll.saturating_sub(1);
        }
        #[allow(clippy::cast_possible_truncation)]
        KeyCode::Down | KeyCode::Char('j') => {
            let total_lines = app
                .inspect_popup
                .as_ref()
                .map_or(0, |s| s.lines().count() as u16);
            let max_scroll = total_lines.saturating_sub(1);
            if app.inspect_scroll < max_scroll {
                app.inspect_scroll += 1;
            }
        }
        _ => {}
    }
}

pub(super) fn handle_confirmation_keys(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Char('y') | KeyCode::Enter => {
            app.show_confirmation = false;
            if let Some((resource_type, engine, id, action)) = app.pending_action.take() {
                match action {
                    PendingAction::PruneDangling => dispatcher::trigger_prune_images(app, false),
                    PendingAction::PruneAll => dispatcher::trigger_prune_images(app, true),
                    PendingAction::PruneVolumes => {
                        crate::app::stats_dispatcher::trigger_prune_volumes(app);
                    }
                    PendingAction::PruneNetworks => {
                        crate::app::stats_dispatcher::trigger_prune_networks(app);
                    }
                    PendingAction::Resource(resource_action) => {
                        dispatcher::execute_resource_action(
                            app,
                            &resource_type,
                            engine,
                            id,
                            resource_action,
                        );
                    }
                }
            }
        }
        KeyCode::Char('a') => {
            app.show_confirmation = false;
            if let Some((resource_type, engine, id, action)) = app.pending_action.take() {
                match action {
                    PendingAction::PruneDangling => dispatcher::trigger_prune_images(app, false),
                    PendingAction::PruneAll => dispatcher::trigger_prune_images(app, true),
                    PendingAction::PruneVolumes => {
                        crate::app::stats_dispatcher::trigger_prune_volumes(app);
                    }
                    PendingAction::PruneNetworks => {
                        crate::app::stats_dispatcher::trigger_prune_networks(app);
                    }
                    PendingAction::Resource(resource_action) => {
                        let related = app.get_related_resources(&resource_type, &id);
                        for (r_type, r_engine, r_id) in related {
                            dispatcher::execute_resource_action(
                                app,
                                &r_type,
                                r_engine,
                                r_id,
                                resource_action,
                            );
                        }
                        dispatcher::execute_resource_action(
                            app,
                            &resource_type,
                            engine,
                            id,
                            resource_action,
                        );
                    }
                }
            }
        }
        KeyCode::Char('n') | KeyCode::Esc => {
            app.show_confirmation = false;
            app.pending_action = None;
        }
        _ => {}
    }
}

pub(super) fn handle_logs_focused_keys(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Esc | KeyCode::Left | KeyCode::Char('h' | 'H' | 'q') => {
            app.logs_focused = false;
            app.logs_state.select(None);
        }
        KeyCode::Up | KeyCode::Char('k') => {
            if let Some(selected) = app.logs_state.selected() {
                if selected > 0 {
                    app.logs_state.select(Some(selected - 1));
                }
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if let Some(selected) = app.logs_state.selected() {
                if selected < app.container_logs.len().saturating_sub(1) {
                    app.logs_state.select(Some(selected + 1));
                }
            }
        }
        KeyCode::Char('y' | 'c') => {
            if let Some(selected) = app.logs_state.selected() {
                if let Some(line) = app.container_logs.get(selected) {
                    if let Ok(mut clipboard) = arboard::Clipboard::new() {
                        let _ = clipboard.set_text(line.clone());
                    }
                }
            }
        }
        KeyCode::Char('x' | 'e' | 'i') => {
            if matches!(app.active_tab, Tab::Running) {
                if let Some(c) = app.running.get(app.selected_index) {
                    app.pending_exec = Some((c.engine.clone(), c.id.clone()));
                    app.exec_form = Some(ExecForm {
                        command: "/bin/sh".to_string(),
                    });
                    app.logs_focused = false;
                    app.logs_state.select(None);
                }
            }
        }
        KeyCode::Char('/') => {
            app.is_filtering = true;
        }
        _ => {}
    }
}

pub(super) fn handle_filter_keys(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Esc => {
            app.filter_query.clear();
            app.is_filtering = false;
        }
        KeyCode::Enter => {
            app.is_filtering = false;
        }
        KeyCode::Backspace => {
            app.filter_query.pop();
        }
        KeyCode::Char(c) => {
            app.filter_query.push(c);
        }
        _ => {}
    }
}

pub(super) fn handle_dashboard_keys(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('/') => {
            app.is_filtering = true;
        }
        KeyCode::Char('b' | 'B') | KeyCode::Esc => {
            app.show_dashboard = false;
        }
        KeyCode::Char('r' | 'R') => {
            crate::app::stats_dispatcher::trigger_refresh_stats(app);
        }
        KeyCode::Char('s' | 'S') => {
            let next = app.dashboard_sort.next();
            app.set_or_toggle_dashboard_sort(next);
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.dashboard_scroll = app.dashboard_scroll.saturating_sub(1);
        }
        KeyCode::Down | KeyCode::Char('j') => {
            let max = dashboard_row_count(app).saturating_sub(1);
            if app.dashboard_scroll < max {
                app.dashboard_scroll += 1;
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            if let Some(pod_id) = selected_dashboard_pod_id(app) {
                if !app.collapsed_pods.remove(&pod_id) {
                    app.collapsed_pods.insert(pod_id);
                }
            }
        }
        KeyCode::Char('?') => app.show_help_tooltip = true,
        _ => {}
    }
}

pub(crate) fn dashboard_row_count(app: &App) -> usize {
    let mut count = 0usize;
    for pod in &app.stats_snapshot.pods {
        count += 1;
        if !app.collapsed_pods.contains(&pod.pod_id) {
            count += pod.containers.len();
        }
    }
    if !app.stats_snapshot.ungrouped_containers.is_empty() {
        count += 1 + app.stats_snapshot.ungrouped_containers.len();
    }
    count
}

pub(crate) fn selected_dashboard_pod_id(app: &App) -> Option<String> {
    let mut row_idx = 0usize;
    for pod in &app.stats_snapshot.pods {
        if row_idx == app.dashboard_scroll {
            return Some(pod.pod_id.clone());
        }
        row_idx += 1;
        if !app.collapsed_pods.contains(&pod.pod_id) {
            row_idx += pod.containers.len();
        }
    }
    None
}

#[allow(clippy::too_many_lines)]
pub(super) fn handle_main_keys(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('b' | 'B') => {
            app.show_dashboard = true;
            app.dashboard_scroll = 0;
            crate::app::stats_dispatcher::trigger_refresh_stats(app);
        }
        KeyCode::Tab => {
            if app.logs_focused {
                app.logs_focused = false;
                app.logs_state.select(None);
                app.active_tab = Tab::Running;
                app.selected_index = app.running_index;
            } else if app.active_tab == Tab::Pods {
                app.logs_focused = true;
            } else {
                app.switch_to_tab(app.active_tab.next());
            }
            dispatcher::trigger_fetch_logs(app);
        }
        KeyCode::Right | KeyCode::Char('l' | 'L') => {
            if matches!(app.active_tab, Tab::Running | Tab::Stopped | Tab::Pods) {
                app.logs_focused = true;
                return;
            }
            app.switch_to_tab(app.active_tab.next());
            dispatcher::trigger_fetch_logs(app);
        }
        KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h' | 'H') => {
            if app.logs_focused {
                app.logs_focused = false;
                app.logs_state.select(None);
                return;
            }
            app.switch_to_tab(app.active_tab.prev());
            dispatcher::trigger_fetch_logs(app);
        }
        KeyCode::Down | KeyCode::Char('j') => {
            let max = app.get_list_len_for_tab(&app.active_tab).saturating_sub(1);
            if app.selected_index < max {
                app.selected_index += 1;
                dispatcher::trigger_fetch_logs(app);
            }
        }
        KeyCode::Up | KeyCode::Char('k') => {
            if app.selected_index > 0 {
                app.selected_index -= 1;
                dispatcher::trigger_fetch_logs(app);
            }
        }
        KeyCode::Char('r') => {
            app.status_message = None;
            dispatcher::trigger_refresh_data(app);
        }
        KeyCode::Char('E') => {
            app.engine_view.next();
            app.selected_index = 0;
            dispatcher::trigger_refresh_data(app);
        }
        KeyCode::Char('s') => match app.active_tab {
            Tab::Running | Tab::Pods => dispatcher::handle_action(app, ResourceAction::Stop),
            Tab::Stopped => dispatcher::handle_action(app, ResourceAction::Start),
            _ => {}
        },
        KeyCode::Char('/') => {
            if matches!(app.active_tab, Tab::Images) {
                app.search_image_form = Some(SearchImageForm::default());
            } else {
                app.is_filtering = true;
            }
        }
        KeyCode::Esc => {
            if !app.filter_query.is_empty() {
                app.filter_query.clear();
            }
        }
        KeyCode::Char('p') => {
            if matches!(app.active_tab, Tab::Images) {
                app.direct_pull_form = Some(DirectPullForm::default());
            }
        }
        KeyCode::Char('P') => match app.active_tab {
            Tab::Pods => {
                app.create_pod_form = Some(CreatePodForm::default());
            }
            Tab::Images => {
                app.pending_action = Some((
                    Tab::Images,
                    "all".into(),
                    "dangling".into(),
                    PendingAction::PruneDangling,
                ));
                app.show_confirmation = true;
            }
            Tab::Volumes => {
                app.pending_action = Some((
                    Tab::Volumes,
                    "all".into(),
                    "volumes".into(),
                    PendingAction::PruneVolumes,
                ));
                app.show_confirmation = true;
            }
            Tab::Networks => {
                app.pending_action = Some((
                    Tab::Networks,
                    "all".into(),
                    "networks".into(),
                    PendingAction::PruneNetworks,
                ));
                app.show_confirmation = true;
            }
            _ => {}
        },
        KeyCode::Char('o' | 'O') => {
            app.filter_orphaned = !app.filter_orphaned;
            app.selected_index = 0;
        }
        KeyCode::Char('X') => {
            if matches!(app.active_tab, Tab::Images) {
                app.pending_action = Some((
                    Tab::Images,
                    "all".into(),
                    "all_unused".into(),
                    PendingAction::PruneAll,
                ));
                app.show_confirmation = true;
            }
        }
        KeyCode::Char('f' | 'F') => {
            if matches!(app.active_tab, Tab::Images) {
                app.filter_dangling_images = !app.filter_dangling_images;
                app.selected_index = 0;
                dispatcher::trigger_fetch_logs(app);
            } else {
                app.is_filtering = true;
            }
        }
        KeyCode::Char('t') => {
            if matches!(app.active_tab, Tab::Images)
                && app.get_filtered_images().get(app.selected_index).is_some()
            {
                app.tag_image_form = Some(TagImageForm::default());
            }
        }
        KeyCode::Char('c') => {
            if matches!(app.active_tab, Tab::Images) {
                app.configure_registries_form = Some(ConfigureRegistriesForm::default());
            }
        }
        KeyCode::Char('i' | 'e') => {
            if matches!(app.active_tab, Tab::Running) {
                if let Some(c) = app.running.get(app.selected_index) {
                    app.pending_exec = Some((c.engine.clone(), c.id.clone()));
                    app.exec_form = Some(ExecForm {
                        command: "/bin/sh".to_string(),
                    });
                    if app.logs_focused {
                        app.logs_focused = false;
                        app.logs_state.select(None);
                    }
                }
            }
        }
        KeyCode::Char('x') => {
            if matches!(app.active_tab, Tab::Running)
                && app.running.get(app.selected_index).is_some()
            {
                app.exec_form = Some(ExecForm {
                    command: String::new(),
                });
                app.logs_focused = false;
                app.logs_state.select(None);
            }
        }
        KeyCode::Char('S' | 'u') => {
            if matches!(app.active_tab, Tab::Stopped) {
                dispatcher::handle_action(app, ResourceAction::Start);
            }
        }
        KeyCode::Char('d') | KeyCode::Delete => {
            dispatcher::handle_action(app, ResourceAction::Remove);
        }
        KeyCode::Enter => handle_primary_action(app),
        KeyCode::Char('?') => app.show_help_tooltip = true,
        KeyCode::Char('g') => dispatcher::trigger_inspect(app),
        _ => {}
    }
}

fn handle_primary_action(app: &mut App) {
    match app.active_tab {
        Tab::Running | Tab::Stopped | Tab::Pods => {
            app.logs_focused = true;
            if !app.container_logs.is_empty() && app.logs_state.selected().is_none() {
                app.logs_state
                    .select(Some(app.container_logs.len().saturating_sub(1)));
            }
        }
        Tab::Images if app.get_filtered_images().get(app.selected_index).is_some() => {
            app.create_container_form = Some(CreateContainerForm::default());
        }
        _ => {}
    }
}
