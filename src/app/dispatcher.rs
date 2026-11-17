use std::sync::Arc;

use crate::action::Action;
use crate::app::state::PendingAction;
use crate::app::{App, Tab};
use lazypod_core::command::{self, CommandCtx};
use lazypod_core::event::CoreEvent;
use lazypod_core::{EngineClient, ResourceAction, ResourceKind, ResourceRef};

/// Number of log lines fetched per snapshot (matches historical behaviour).
const LOG_TAIL: usize = 50;

/// Build a headless [`CommandCtx`] from current application state.
fn build_ctx(app: &App) -> CommandCtx {
    CommandCtx::new(
        Arc::clone(&app.engine_client) as Arc<dyn EngineClient>,
        app.get_active_engines(),
    )
}

/// Map a resource tab to the kind of resource it lists.
#[must_use]
fn kind_for_tab(tab: &Tab) -> ResourceKind {
    match tab {
        Tab::Running | Tab::Stopped => ResourceKind::Container,
        Tab::Images => ResourceKind::Image,
        Tab::Volumes => ResourceKind::Volume,
        Tab::Networks => ResourceKind::Network,
        Tab::Pods => ResourceKind::Pod,
    }
}

/// Send one event over the action channel, ignoring closed receivers.
fn send(tx: Option<&tokio::sync::mpsc::UnboundedSender<Action>>, event: CoreEvent) {
    if let Some(sender) = tx {
        let _ = sender.send(event.into());
    }
}

/// Dispatch asynchronous data query to refresh all containers, images,
/// volumes, networks, and pods.
pub fn trigger_refresh_data(app: &mut App) {
    let ctx = build_ctx(app);
    let tx = app.action_tx.clone();

    tracing::debug!("Triggering data refresh for engines: {:?}", ctx.engines);

    tokio::spawn(async move {
        let (data, partial_errors) = match command::snapshot(&ctx).await {
            Ok(result) => result,
            Err(e) => {
                send(
                    tx.as_ref(),
                    CoreEvent::Error {
                        message: e.to_string(),
                    },
                );
                return;
            }
        };
        for message in partial_errors {
            tracing::warn!("Partial refresh failure: {message}");
            send(tx.as_ref(), CoreEvent::Error { message });
        }

        tracing::debug!(
            "DataRefreshed: {} running, {} stopped, {} images, {} volumes, {} networks, {} pods",
            data.running.len(),
            data.stopped.len(),
            data.images.len(),
            data.volumes.len(),
            data.networks.len(),
            data.pods.len()
        );

        send(
            tx.as_ref(),
            CoreEvent::Snapshot {
                generated_at: data.generated_at,
                running: data.running,
                stopped: data.stopped,
                images: data.images,
                volumes: data.volumes,
                networks: data.networks,
                pods: data.pods,
                pod_groups: data.pod_groups,
                ungrouped_containers: data.ungrouped_containers,
            },
        );
    });
}

/// Fetch logs for the currently selected container or pod, or image history
/// if on images tab.
pub fn trigger_fetch_logs(app: &mut App) {
    if matches!(app.active_tab, Tab::Images) {
        trigger_fetch_image_history(app);
        return;
    }

    let reference = match app.active_tab {
        Tab::Running => app
            .running
            .get(app.selected_index)
            .map(|c| (c.engine.clone(), c.id.clone(), false)),
        Tab::Stopped => app
            .stopped
            .get(app.selected_index)
            .map(|c| (c.engine.clone(), c.id.clone(), false)),
        Tab::Pods => app
            .pods
            .get(app.selected_index)
            .map(|p| (p.engine.clone(), p.id.clone(), true)),
        _ => None,
    };

    if let Some((engine, id, is_pod)) = reference {
        let kind = if is_pod {
            ResourceKind::Pod
        } else {
            ResourceKind::Container
        };
        let reference = ResourceRef { kind, engine, id };
        let ctx = build_ctx(app);
        let tx = app.action_tx.clone();
        tokio::spawn(async move {
            // Log fetch failures degrade to an empty snapshot (historical).
            let logs = if is_pod {
                command::pod_logs(&ctx, &reference, LOG_TAIL)
                    .await
                    .unwrap_or_default()
            } else {
                command::container_logs(&ctx, &reference, LOG_TAIL)
                    .await
                    .unwrap_or_default()
            };
            send(tx.as_ref(), CoreEvent::LogsRefreshed { logs });
        });
    } else {
        app.container_logs.clear();
        app.logs_state.select(None);
    }
}

/// Fetch layer history for the currently selected image.
pub fn trigger_fetch_image_history(app: &mut App) {
    if let Some(img) = app.get_filtered_images().get(app.selected_index) {
        let reference = ResourceRef {
            kind: ResourceKind::Image,
            engine: img.engine.clone(),
            id: img.id.clone(),
        };
        let ctx = build_ctx(app);
        let tx = app.action_tx.clone();
        tokio::spawn(async move {
            let history = command::image_history(&ctx, &reference)
                .await
                .unwrap_or_default();
            send(tx.as_ref(), CoreEvent::ImageHistoryRefreshed { history });
        });
    } else {
        app.image_history.clear();
    }
}

/// Trigger an inspect query for the currently selected resource.
pub fn trigger_inspect(app: &mut App) {
    if let Some((tab, engine, id)) = app.get_selected_resource() {
        let reference = ResourceRef {
            kind: kind_for_tab(&tab),
            engine,
            id,
        };
        let ctx = build_ctx(app);
        let tx = app.action_tx.clone();
        tokio::spawn(async move {
            match command::inspect(&ctx, &reference).await {
                Ok(output) => send(tx.as_ref(), CoreEvent::InspectResult { output }),
                Err(e) => send(
                    tx.as_ref(),
                    CoreEvent::Error {
                        message: e.to_string(),
                    },
                ),
            }
        });
    }
}

/// Request a resource action (e.g. stop, start, rm), asking for confirmation
/// if destructive.
pub fn handle_action(app: &mut App, action: ResourceAction) {
    if action.destructive() {
        if let Some((tab, engine, id)) = app.get_selected_resource() {
            app.pending_action = Some((tab, engine, id, PendingAction::Resource(action)));
            app.show_confirmation = true;
        }
        return;
    }

    if let Some((tab, engine, id)) = app.get_selected_resource() {
        spawn_resource_action(app, &tab, engine, id, action);
    }
}

/// Execute a confirmed resource action.
pub fn execute_resource_action(
    app: &App,
    resource_type: &Tab,
    engine: String,
    id: String,
    action: ResourceAction,
) {
    spawn_resource_action(app, resource_type, engine, id, action);
}

/// Spawn the async task for a resource action.
pub fn spawn_resource_action(
    app: &App,
    tab: &Tab,
    engine: String,
    id: String,
    action: ResourceAction,
) {
    let reference = ResourceRef {
        kind: kind_for_tab(tab),
        engine,
        id,
    };
    let ctx = build_ctx(app);
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        match command::apply_action(&ctx, &reference, action).await {
            Ok(()) => send(tx.as_ref(), CoreEvent::ActionComplete),
            Err(e) => send(
                tx.as_ref(),
                CoreEvent::Error {
                    message: e.to_string(),
                },
            ),
        }
    });
}

/// Submit container creation form.
pub fn submit_create_container(app: &mut App) {
    if let Some(form) = app.create_container_form.take() {
        if let Some(img) = app.images.get(app.selected_index) {
            let target_engine = img.engine.clone();
            let client = Arc::clone(&app.engine_client);
            let tx = app.action_tx.clone();
            let img_id = img.id.clone();
            tokio::spawn(async move {
                let result = client
                    .run_container(
                        &target_engine,
                        &img_id,
                        &form.name,
                        &form.ports,
                        &form.env,
                        &form.command,
                    )
                    .await;
                match result {
                    Ok(()) => send(tx.as_ref(), CoreEvent::ActionComplete),
                    Err(e) => send(
                        tx.as_ref(),
                        CoreEvent::Error {
                            message: e.to_string(),
                        },
                    ),
                }
            });
        }
    }
}

/// Submit pod creation form.
pub fn submit_create_pod(app: &mut App) {
    if let Some(form) = app.create_pod_form.take() {
        let engine = app.get_default_target_engine();
        let client = Arc::clone(&app.engine_client);
        let tx = app.action_tx.clone();

        let mut shares = Vec::new();
        if form.share_pid {
            shares.push("pid");
        }
        if form.share_net {
            shares.push("net");
        }
        let share_str = shares.join(",");

        tokio::spawn(async move {
            let result = client
                .create_pod(&engine, &form.name, &form.network, &share_str)
                .await;
            match result {
                Ok(()) => send(tx.as_ref(), CoreEvent::ActionComplete),
                Err(e) => send(
                    tx.as_ref(),
                    CoreEvent::Error {
                        message: e.to_string(),
                    },
                ),
            }
        });
    }
}

/// Direct image pull task.
pub fn pull_image_direct(app: &mut App, img: String) {
    app.is_pulling = true;
    let target = app.get_default_target_engine();
    let client = Arc::clone(&app.engine_client);
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        let _ = client.pull_image(&target, &img).await;
        send(tx.as_ref(), CoreEvent::PullComplete);
    });
}

/// Image search query task.
pub fn search_images(app: &mut App, query: String) {
    if let Some(form) = &mut app.search_image_form {
        form.is_searching = true;
    }
    let ctx = build_ctx(app);
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        if let Ok(results) = command::search_images(&ctx, &query).await {
            send(tx.as_ref(), CoreEvent::SearchResults { results });
        }
    });
}

/// Configure unqualified search registries task.
pub fn configure_registries(app: &mut App, registries: String) {
    let client = Arc::clone(&app.engine_client);
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        let _ = client.configure_registries(&registries).await;
        send(tx.as_ref(), CoreEvent::ActionComplete);
    });
    app.configure_registries_form = None;
}

/// Prune images task (dangling only or all unused).
pub fn trigger_prune_images(app: &App, all: bool) {
    let engines = app.get_active_engines();
    let client = Arc::clone(&app.engine_client);
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        let result = client.prune_images(&engines, all).await;
        match result {
            Ok(msg) => send(tx.as_ref(), CoreEvent::PruneComplete { message: msg }),
            Err(e) => send(
                tx.as_ref(),
                CoreEvent::Error {
                    message: e.to_string(),
                },
            ),
        }
    });
}

/// Submit image tagging form.
pub fn submit_tag_image(app: &mut App) {
    if let Some(form) = app.tag_image_form.take() {
        let tag = form.target_tag.trim().to_string();
        if tag.is_empty() {
            return;
        }
        if let Some(img) = app.get_filtered_images().get(app.selected_index) {
            let engine = img.engine.clone();
            let id = img.id.clone();
            let client = Arc::clone(&app.engine_client);
            let tx = app.action_tx.clone();
            tokio::spawn(async move {
                let result = client.tag_image(&engine, &id, &tag).await;
                match result {
                    Ok(()) => send(tx.as_ref(), CoreEvent::ActionComplete),
                    Err(e) => send(
                        tx.as_ref(),
                        CoreEvent::Error {
                            message: e.to_string(),
                        },
                    ),
                }
            });
        }
    }
}
