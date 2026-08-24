//! Text-entry form handlers: each function owns the keypresses for one
//! modal popup form.

use crossterm::event::KeyCode;

use crate::app::dispatcher;
use crate::app::App;

pub(super) fn handle_create_pod_keys(app: &mut App, code: KeyCode) {
    if let Some(form) = &mut app.create_pod_form {
        match code {
            KeyCode::Esc => app.create_pod_form = None,
            KeyCode::Enter => {
                dispatcher::submit_create_pod(app);
            }
            KeyCode::Tab | KeyCode::Down => form.next_field(),
            KeyCode::BackTab | KeyCode::Up => form.prev_field(),
            KeyCode::Backspace => match form.active_field {
                0 => {
                    form.name.pop();
                }
                1 => {
                    form.network.pop();
                }
                _ => {}
            },
            KeyCode::Char(' ') => match form.active_field {
                2 => form.share_pid = !form.share_pid,
                3 => form.share_net = !form.share_net,
                _ => {}
            },
            KeyCode::Char(c) => match form.active_field {
                0 => form.name.push(c),
                1 => form.network.push(c),
                _ => {}
            },
            _ => {}
        }
    }
}

pub(super) fn handle_direct_pull_keys(app: &mut App, code: KeyCode) {
    let mut pull_image_direct = None;
    if let Some(form) = &mut app.direct_pull_form {
        if app.is_pulling {
            return;
        }
        match code {
            KeyCode::Esc => app.direct_pull_form = None,
            KeyCode::Enter => {
                let text = form.image.trim().to_string();
                if !text.is_empty() {
                    pull_image_direct = Some(text);
                }
            }
            KeyCode::Backspace => {
                form.image.pop();
            }
            KeyCode::Char(c) => form.image.push(c),
            _ => {}
        }
    }

    if let Some(img) = pull_image_direct {
        dispatcher::pull_image_direct(app, img);
    }
}

pub(super) fn handle_configure_registries_keys(app: &mut App, code: KeyCode) {
    let mut submit_registries = None;
    if let Some(form) = &mut app.configure_registries_form {
        match code {
            KeyCode::Esc => app.configure_registries_form = None,
            KeyCode::Enter => submit_registries = Some(form.registries.clone()),
            KeyCode::Backspace => {
                form.registries.pop();
            }
            KeyCode::Char(c) => form.registries.push(c),
            _ => {}
        }
    }

    if let Some(regs) = submit_registries {
        dispatcher::configure_registries(app, regs);
    }
}

pub(super) fn handle_exec_form_keys(app: &mut App, code: KeyCode) {
    let mut submit_exec = false;
    if let Some(form) = &mut app.exec_form {
        match code {
            KeyCode::Esc => {
                app.exec_form = None;
                app.pending_exec = None;
            }
            KeyCode::Enter => submit_exec = true,
            KeyCode::Backspace => {
                form.command.pop();
            }
            KeyCode::Char(c) => form.command.push(c),
            _ => {}
        }
    }

    if submit_exec {
        if let Some(c) = app.running.get(app.selected_index) {
            app.pending_exec = Some((c.engine.clone(), c.id.clone()));
        }
    }
}

pub(super) fn handle_search_image_keys(app: &mut App, code: KeyCode) {
    let mut action_search = None;
    let mut action_pull = None;

    if let Some(form) = &mut app.search_image_form {
        if app.is_pulling {
            return;
        }
        match code {
            KeyCode::Esc => {
                app.search_image_form = None;
            }
            KeyCode::Enter => {
                if form.results.is_empty() {
                    action_search = Some(form.query.clone());
                } else if let Some(res) = form.results.get(form.selected) {
                    action_pull = Some(res.name.clone());
                }
            }
            KeyCode::Down | KeyCode::Tab => {
                if !form.results.is_empty() && form.selected < form.results.len().saturating_sub(1)
                {
                    form.selected += 1;
                }
            }
            KeyCode::Up | KeyCode::BackTab => {
                form.selected = form.selected.saturating_sub(1);
            }
            KeyCode::Backspace => {
                if !form.results.is_empty() {
                    form.results.clear();
                }
                form.query.pop();
            }
            KeyCode::Char(c) => {
                if !form.results.is_empty() {
                    form.results.clear();
                }
                form.query.push(c);
            }
            _ => {}
        }
    }

    if let Some(query) = action_search {
        dispatcher::search_images(app, query);
    } else if let Some(name) = action_pull {
        dispatcher::pull_image_direct(app, name);
    }
}

pub(super) fn handle_create_container_keys(app: &mut App, code: KeyCode) {
    if let Some(form) = &mut app.create_container_form {
        match code {
            KeyCode::Esc => {
                app.create_container_form = None;
            }
            KeyCode::Enter => {
                dispatcher::submit_create_container(app);
            }
            KeyCode::Tab | KeyCode::Down => form.next_field(),
            KeyCode::BackTab | KeyCode::Up => form.prev_field(),
            KeyCode::Backspace => {
                let field = match form.active_field {
                    0 => &mut form.name,
                    1 => &mut form.command,
                    2 => &mut form.ports,
                    _ => &mut form.env,
                };
                field.pop();
            }
            KeyCode::Char(c) => {
                let field = match form.active_field {
                    0 => &mut form.name,
                    1 => &mut form.command,
                    2 => &mut form.ports,
                    _ => &mut form.env,
                };
                field.push(c);
            }
            _ => {}
        }
    }
}

pub(super) fn handle_tag_image_keys(app: &mut App, code: KeyCode) {
    if let Some(form) = &mut app.tag_image_form {
        match code {
            KeyCode::Esc => {
                app.tag_image_form = None;
            }
            KeyCode::Enter => {
                dispatcher::submit_tag_image(app);
            }
            KeyCode::Backspace => {
                form.target_tag.pop();
            }
            KeyCode::Char(c) => {
                form.target_tag.push(c);
            }
            _ => {}
        }
    }
}
