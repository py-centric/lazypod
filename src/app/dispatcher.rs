use crate::action::Action;
use crate::app::state::PendingAction;
use crate::app::{App, Tab};
use chrono::Utc;
use lazypod_core::event::CoreEvent;
use lazypod_core::ResourceAction;

/// Flatten a query result into its value, reporting partial failure over the
/// action channel and falling back to the provided default.
fn flatten_or_report<T>(
    result: anyhow::Result<T>,
    label: &str,
    tx: Option<&tokio::sync::mpsc::UnboundedSender<Action>>,
    fallback: impl FnOnce() -> T,
) -> T {
    match result {
        Ok(value) => value,
        Err(e) => {
            if let Some(tx) = tx {
                let _ = tx.send(
                    CoreEvent::Error {
                        message: format!("{label}: {e}"),
                    }
                    .into(),
                );
            }
            fallback()
        }
    }
}

/// Dispatch asynchronous data query to refresh all containers, images, volumes, networks, and pods.
pub fn trigger_refresh_data(app: &mut App) {
    let engines = app.get_active_engines();
    let client = app.engine_client.clone();
    let tx = app.action_tx.clone();

    tracing::debug!("Triggering data refresh for engines: {engines:?}");

    tokio::spawn(async move {
        let (containers_res, images_res, volumes_res, networks_res, pods_res) = tokio::join!(
            client.get_containers(&engines),
            client.get_images(&engines),
            client.get_volumes(&engines),
            client.get_networks(&engines),
            client.get_pods(&engines)
        );

        let containers = flatten_or_report(containers_res, "Containers", tx.as_ref(), Vec::new);
        let running: Vec<lazypod_core::Container> = containers
            .iter()
            .filter(|x| x.is_running())
            .cloned()
            .collect();
        let stopped: Vec<lazypod_core::Container> = containers
            .iter()
            .filter(|x| !x.is_running())
            .cloned()
            .collect();

        let images = flatten_or_report(images_res, "Images", tx.as_ref(), Vec::new);
        let volumes = flatten_or_report(volumes_res, "Volumes", tx.as_ref(), Vec::new);
        let networks = flatten_or_report(networks_res, "Networks", tx.as_ref(), Vec::new);
        let pods = flatten_or_report(pods_res, "Pods", tx.as_ref(), Vec::new);

        tracing::debug!(
            "DataRefreshed: {} running, {} stopped, {} images, {} volumes, {} networks, {} pods",
            running.len(),
            stopped.len(),
            images.len(),
            volumes.len(),
            networks.len(),
            pods.len()
        );

        if let Some(tx) = tx {
            let _ = tx.send(
                CoreEvent::Snapshot {
                    running,
                    stopped,
                    images,
                    volumes,
                    networks,
                    pods,
                    generated_at: Utc::now(),
                }
                .into(),
            );
        }
    });
}

/// Fetch logs for the currently selected container or pod, or image history if on images tab.
pub fn trigger_fetch_logs(app: &mut App) {
    if matches!(app.active_tab, Tab::Images) {
        trigger_fetch_image_history(app);
        return;
    }

    let (engine, id, is_pod) = match app.active_tab {
        Tab::Running => {
            if let Some(c) = app.running.get(app.selected_index) {
                (Some(c.engine.clone()), Some(c.id.clone()), false)
            } else {
                (None, None, false)
            }
        }
        Tab::Stopped => {
            if let Some(c) = app.stopped.get(app.selected_index) {
                (Some(c.engine.clone()), Some(c.id.clone()), false)
            } else {
                (None, None, false)
            }
        }
        Tab::Pods => {
            if let Some(p) = app.pods.get(app.selected_index) {
                (Some(p.engine.clone()), Some(p.id.clone()), true)
            } else {
                (None, None, false)
            }
        }
        _ => (None, None, false),
    };

    if let (Some(engine), Some(id)) = (engine, id) {
        let client = app.engine_client.clone();
        let tx = app.action_tx.clone();
        tokio::spawn(async move {
            let logs = if is_pod {
                client.get_pod_logs(&engine, &id).await.unwrap_or_default()
            } else {
                client
                    .get_container_logs(&engine, &id)
                    .await
                    .unwrap_or_default()
            };
            if let Some(tx) = tx {
                let _ = tx.send(CoreEvent::LogsRefreshed { logs }.into());
            }
        });
    } else {
        app.container_logs.clear();
        app.logs_state.select(None);
    }
}

/// Fetch layer history for the currently selected image.
pub fn trigger_fetch_image_history(app: &mut App) {
    if let Some(img) = app.get_filtered_images().get(app.selected_index) {
        let engine = img.engine.clone();
        let id = img.id.clone();
        let client = app.engine_client.clone();
        let tx = app.action_tx.clone();
        tokio::spawn(async move {
            let history = client
                .get_image_history(&engine, &id)
                .await
                .unwrap_or_default();
            if let Some(tx) = tx {
                let _ = tx.send(CoreEvent::ImageHistoryRefreshed { history }.into());
            }
        });
    } else {
        app.image_history.clear();
    }
}

/// Trigger an inspect query for the currently selected resource.
pub fn trigger_inspect(app: &mut App) {
    let resource = app.get_selected_resource();
    if let Some((_, engine, id)) = resource {
        let client = app.engine_client.clone();
        let tx = app.action_tx.clone();
        tokio::spawn(async move {
            let result = client.get_container_inspect(&engine, &id).await;
            if let Some(tx) = tx {
                match result {
                    Ok(output) => {
                        let _ = tx.send(CoreEvent::InspectResult { output }.into());
                    }
                    Err(e) => {
                        let _ = tx.send(
                            CoreEvent::Error {
                                message: e.to_string(),
                            }
                            .into(),
                        );
                    }
                }
            }
        });
    }
}

/// Request a resource action (e.g. stop, start, rm), asking for confirmation if destructive.
pub fn handle_action(app: &mut App, action: ResourceAction) {
    if action.destructive() {
        if let Some((tab, engine, id)) = app.get_selected_resource() {
            app.pending_action = Some((tab, engine, id, PendingAction::Resource(action)));
            app.show_confirmation = true;
        }
        return;
    }

    if let Some((tab, engine, id)) = app.get_selected_resource() {
        spawn_resource_action(app, tab, engine, id, action);
    }
}

/// Execute a confirmed resource action.
pub fn execute_resource_action(
    app: &App,
    resource_type: Tab,
    engine: String,
    id: String,
    action: ResourceAction,
) {
    spawn_resource_action(app, resource_type, engine, id, action);
}

/// Spawn the async task for a resource action.
pub fn spawn_resource_action(
    app: &App,
    tab: Tab,
    engine: String,
    id: String,
    action: ResourceAction,
) {
    let client = app.engine_client.clone();
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        let result = match tab {
            Tab::Running | Tab::Stopped => client.action_container(&engine, &id, action).await,
            Tab::Images => client.action_image(&engine, &id, action).await,
            Tab::Volumes => client.action_volume(&engine, &id, action).await,
            Tab::Networks => client.action_network(&engine, &id, action).await,
            Tab::Pods => client.action_pod(&engine, &id, action).await,
        };
        if let Some(tx) = tx {
            match result {
                Ok(()) => {
                    let _ = tx.send(CoreEvent::ActionComplete.into());
                }
                Err(e) => {
                    let _ = tx.send(
                        CoreEvent::Error {
                            message: e.to_string(),
                        }
                        .into(),
                    );
                }
            }
        }
    });
}

/// Submit container creation form.
pub fn submit_create_container(app: &mut App) {
    if let Some(form) = app.create_container_form.take() {
        if let Some(img) = app.images.get(app.selected_index) {
            let target_engine = img.engine.clone();
            let client = app.engine_client.clone();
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
                if let Some(tx) = tx {
                    match result {
                        Ok(()) => {
                            let _ = tx.send(CoreEvent::ActionComplete.into());
                        }
                        Err(e) => {
                            let _ = tx.send(
                                CoreEvent::Error {
                                    message: e.to_string(),
                                }
                                .into(),
                            );
                        }
                    }
                }
            });
        }
    }
}

/// Submit pod creation form.
pub fn submit_create_pod(app: &mut App) {
    if let Some(form) = app.create_pod_form.take() {
        let engine = app.get_default_target_engine();
        let client = app.engine_client.clone();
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
            if let Some(tx) = tx {
                match result {
                    Ok(()) => {
                        let _ = tx.send(CoreEvent::ActionComplete.into());
                    }
                    Err(e) => {
                        let _ = tx.send(
                            CoreEvent::Error {
                                message: e.to_string(),
                            }
                            .into(),
                        );
                    }
                }
            }
        });
    }
}

/// Direct image pull task.
pub fn pull_image_direct(app: &mut App, img: String) {
    app.is_pulling = true;
    let target = app.get_default_target_engine();
    let client = app.engine_client.clone();
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        let _ = client.pull_image(&target, &img).await;
        if let Some(tx) = tx {
            let _ = tx.send(CoreEvent::PullComplete.into());
        }
    });
}

/// Image search query task.
pub fn search_images(app: &mut App, query: String) {
    if let Some(form) = &mut app.search_image_form {
        form.is_searching = true;
    }
    let engines = app.get_active_engines();
    let client = app.engine_client.clone();
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        if let Ok(results) = client.search_images(&engines, &query).await {
            if let Some(tx) = tx {
                let _ = tx.send(CoreEvent::SearchResults { results }.into());
            }
        }
    });
}

/// Configure unqualified search registries task.
pub fn configure_registries(app: &mut App, registries: String) {
    let client = app.engine_client.clone();
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        let _ = client.configure_registries(&registries).await;
        if let Some(tx) = tx {
            let _ = tx.send(CoreEvent::ActionComplete.into());
        }
    });
    app.configure_registries_form = None;
}

/// Prune images task (dangling only or all unused).
pub fn trigger_prune_images(app: &App, all: bool) {
    let engines = app.get_active_engines();
    let client = app.engine_client.clone();
    let tx = app.action_tx.clone();
    tokio::spawn(async move {
        let result = client.prune_images(&engines, all).await;
        if let Some(tx) = tx {
            match result {
                Ok(msg) => {
                    let _ = tx.send(CoreEvent::PruneComplete { message: msg }.into());
                }
                Err(e) => {
                    let _ = tx.send(
                        CoreEvent::Error {
                            message: e.to_string(),
                        }
                        .into(),
                    );
                }
            }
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
            let client = app.engine_client.clone();
            let tx = app.action_tx.clone();
            tokio::spawn(async move {
                let result = client.tag_image(&engine, &id, &tag).await;
                if let Some(tx) = tx {
                    match result {
                        Ok(()) => {
                            let _ = tx.send(CoreEvent::ActionComplete.into());
                        }
                        Err(e) => {
                            let _ = tx.send(
                                CoreEvent::Error {
                                    message: e.to_string(),
                                }
                                .into(),
                            );
                        }
                    }
                }
            });
        }
    }
}
