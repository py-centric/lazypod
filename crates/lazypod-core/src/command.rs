// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

//! Headless core commands shared by every frontend.
//!
//! Each function takes a [`CommandCtx`] and performs exactly one engine
//! interaction, returning serializable data or errors. Frontends (the TUI
//! dispatcher, future IPC servers) adapt these into their own event types.

use std::sync::Arc;

use anyhow::{anyhow, Result};
use chrono::Utc;

use crate::engine::EngineClient;
use crate::models::{Container, Image, Network, Pod, SearchResult, Volume};
use crate::resource_action::{ResourceAction, ResourceKind, ResourceRef};

/// Shared context for headless core commands: the engine client plus the
/// list of engines to operate on.
pub struct CommandCtx {
    pub client: Arc<dyn EngineClient>,
    pub engines: Vec<String>,
}

impl CommandCtx {
    #[must_use]
    pub fn new(client: Arc<dyn EngineClient>, engines: Vec<String>) -> Self {
        Self { client, engines }
    }
}

/// Complete inventory snapshot across all engines.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotData {
    pub running: Vec<Container>,
    pub stopped: Vec<Container>,
    pub images: Vec<Image>,
    pub volumes: Vec<Volume>,
    pub networks: Vec<Network>,
    pub pods: Vec<Pod>,
    pub generated_at: chrono::DateTime<Utc>,
}

/// Fetch a full inventory snapshot.
///
/// Preserves per-query partial-failure semantics: a failed category yields
/// an empty list plus one descriptive entry in `partial_errors` instead of
/// failing the whole snapshot. The snapshot only fails outright when every
/// category errored and nothing could be collected at all.
///
/// # Errors
/// Reserved for catastrophic failures; individual query failures are
/// reported through the returned error list instead.
pub async fn snapshot(ctx: &CommandCtx) -> Result<(SnapshotData, Vec<String>)> {
    let (containers_res, images_res, volumes_res, networks_res, pods_res) = tokio::join!(
        ctx.client.get_containers(&ctx.engines),
        ctx.client.get_images(&ctx.engines),
        ctx.client.get_volumes(&ctx.engines),
        ctx.client.get_networks(&ctx.engines),
        ctx.client.get_pods(&ctx.engines)
    );

    let mut partial_errors = Vec::new();

    let containers = flatten(containers_res, "Containers", &mut partial_errors);
    let running = containers
        .iter()
        .filter(|x| x.is_running())
        .cloned()
        .collect();
    let stopped = containers
        .iter()
        .filter(|x| !x.is_running())
        .cloned()
        .collect();

    let images = flatten(images_res, "Images", &mut partial_errors);
    let volumes = flatten(volumes_res, "Volumes", &mut partial_errors);
    let networks = flatten(networks_res, "Networks", &mut partial_errors);
    let pods = flatten(pods_res, "Pods", &mut partial_errors);

    Ok((
        SnapshotData {
            running,
            stopped,
            images,
            volumes,
            networks,
            pods,
            generated_at: Utc::now(),
        },
        partial_errors,
    ))
}

fn flatten<T>(result: Result<Vec<T>>, label: &str, partial_errors: &mut Vec<String>) -> Vec<T> {
    match result {
        Ok(value) => value,
        Err(e) => {
            partial_errors.push(format!("{label}: {e}"));
            Vec::new()
        }
    }
}

/// Fetch a bounded log snapshot for a container resource.
///
/// # Errors
/// Fails if the reference is not container-kind or the engine call fails.
pub async fn container_logs(
    ctx: &CommandCtx,
    reference: &ResourceRef,
    tail: usize,
) -> Result<Vec<String>> {
    if reference.kind != ResourceKind::Container {
        return Err(anyhow!(
            "container_logs requires a container reference, got {}",
            reference.kind.as_str()
        ));
    }
    ctx.client
        .get_container_logs(&reference.engine, &reference.id, tail)
        .await
}

/// Fetch a bounded log snapshot for a pod resource.
///
/// # Errors
/// Fails if the reference is not pod-kind or the engine call fails.
pub async fn pod_logs(
    ctx: &CommandCtx,
    reference: &ResourceRef,
    tail: usize,
) -> Result<Vec<String>> {
    if reference.kind != ResourceKind::Pod {
        return Err(anyhow!(
            "pod_logs requires a pod reference, got {}",
            reference.kind.as_str()
        ));
    }
    ctx.client
        .get_pod_logs(&reference.engine, &reference.id, tail)
        .await
}

/// Inspect the referenced resource and return pretty-printed JSON output.
///
/// # Errors
/// Fails if the reference is not container-kind or the engine call fails.
pub async fn inspect(ctx: &CommandCtx, reference: &ResourceRef) -> Result<String> {
    if reference.kind != ResourceKind::Container {
        return Err(anyhow!(
            "inspect requires a container reference, got {}",
            reference.kind.as_str()
        ));
    }
    ctx.client
        .get_container_inspect(&reference.engine, &reference.id)
        .await
}

/// Fetch layer history for the referenced image.
///
/// # Errors
/// Fails if the reference is not image-kind or the engine call fails.
pub async fn image_history(ctx: &CommandCtx, reference: &ResourceRef) -> Result<Vec<String>> {
    if reference.kind != ResourceKind::Image {
        return Err(anyhow!(
            "image_history requires an image reference, got {}",
            reference.kind.as_str()
        ));
    }
    ctx.client
        .get_image_history(&reference.engine, &reference.id)
        .await
}

/// Search remote registries for images matching `term`.
///
/// # Errors
/// Fails when the engine search cannot be executed at all.
pub async fn search_images(ctx: &CommandCtx, term: &str) -> Result<Vec<SearchResult>> {
    ctx.client.search_images(&ctx.engines, term).await
}

/// Apply a typed action to the referenced resource.
///
/// Dispatches on [`ResourceRef::kind`] to the matching engine verb.
///
/// # Errors
/// Fails when the engine rejects the mutation or cannot be reached.
pub async fn apply_action(
    ctx: &CommandCtx,
    reference: &ResourceRef,
    action: ResourceAction,
) -> Result<()> {
    match reference.kind {
        ResourceKind::Container => {
            ctx.client
                .action_container(&reference.engine, &reference.id, action)
                .await
        }
        ResourceKind::Image => {
            ctx.client
                .action_image(&reference.engine, &reference.id, action)
                .await
        }
        ResourceKind::Volume => {
            ctx.client
                .action_volume(&reference.engine, &reference.id, action)
                .await
        }
        ResourceKind::Network => {
            ctx.client
                .action_network(&reference.engine, &reference.id, action)
                .await
        }
        ResourceKind::Pod => {
            ctx.client
                .action_pod(&reference.engine, &reference.id, action)
                .await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::Mutex;

    /// Configurable fake engine: selected list queries fail to exercise
    /// partial-failure semantics; mutations are recorded for dispatch tests.
    #[derive(Default)]
    struct FakeEngine {
        fail_containers: bool,
        fail_volumes: bool,
        actions: Mutex<Vec<(String, String, ResourceAction)>>,
        last_tail: Mutex<Option<usize>>,
    }

    impl FakeEngine {
        fn container_fixture() -> Vec<Container> {
            vec![Container {
                id: "c1".into(),
                image: "alpine".into(),
                command: None,
                created: None,
                state: Some(serde_json::Value::String("running".into())),
                status: None,
                names: None,
                name: Some("web".into()),
                ports: None,
                pod_id: None,
                engine: "fake".into(),
            }]
        }

        fn recorded(&self) -> Vec<(String, String, ResourceAction)> {
            self.actions.lock().expect("lock").clone()
        }
    }

    #[async_trait]
    impl EngineClient for FakeEngine {
        async fn get_containers(&self, _engines: &[String]) -> Result<Vec<Container>> {
            if self.fail_containers {
                return Err(anyhow!("engine unreachable"));
            }
            Ok(Self::container_fixture())
        }
        async fn get_images(&self, _engines: &[String]) -> Result<Vec<Image>> {
            Ok(vec![])
        }
        async fn get_volumes(&self, _engines: &[String]) -> Result<Vec<Volume>> {
            if self.fail_volumes {
                return Err(anyhow!("volume daemon down"));
            }
            Ok(vec![])
        }
        async fn get_networks(&self, _engines: &[String]) -> Result<Vec<Network>> {
            Ok(vec![])
        }
        async fn get_pods(&self, _engines: &[String]) -> Result<Vec<Pod>> {
            Ok(vec![])
        }
        async fn get_container_logs(
            &self,
            _engine: &str,
            id: &str,
            tail: usize,
        ) -> Result<Vec<String>> {
            *self.last_tail.lock().expect("lock") = Some(tail);
            Ok(vec![format!("{id} log line")])
        }
        async fn get_pod_logs(
            &self,
            _engine: &str,
            _pod_id: &str,
            _tail: usize,
        ) -> Result<Vec<String>> {
            Ok(vec!["pod line".into()])
        }
        async fn action_container(
            &self,
            engine: &str,
            id: &str,
            action: ResourceAction,
        ) -> Result<()> {
            self.actions
                .lock()
                .expect("lock")
                .push((engine.to_string(), id.to_string(), action));
            Ok(())
        }
        async fn run_container(
            &self,
            _engine: &str,
            _image: &str,
            _name: &str,
            _ports: &str,
            _env: &str,
            _command: &str,
        ) -> Result<()> {
            Ok(())
        }
        async fn create_pod(
            &self,
            _engine: &str,
            _name: &str,
            _network: &str,
            _share: &str,
        ) -> Result<()> {
            Ok(())
        }
        async fn search_images(
            &self,
            _engines: &[String],
            term: &str,
        ) -> Result<Vec<SearchResult>> {
            Ok(vec![SearchResult {
                index: "1".into(),
                name: format!("{term}-image"),
                description: String::new(),
                stars: 1,
                official: "[OK]".into(),
            }])
        }
        async fn pull_image(&self, _engine: &str, _image: &str) -> Result<()> {
            Ok(())
        }
        async fn action_image(
            &self,
            _engine: &str,
            _id: &str,
            _action: ResourceAction,
        ) -> Result<()> {
            Ok(())
        }
        async fn action_volume(
            &self,
            _engine: &str,
            _id: &str,
            _action: ResourceAction,
        ) -> Result<()> {
            Ok(())
        }
        async fn action_network(
            &self,
            _engine: &str,
            _id: &str,
            _action: ResourceAction,
        ) -> Result<()> {
            Ok(())
        }
        async fn action_pod(
            &self,
            _engine: &str,
            _id: &str,
            _action: ResourceAction,
        ) -> Result<()> {
            Ok(())
        }
        async fn get_container_inspect(&self, _engine: &str, id: &str) -> Result<String> {
            Ok(format!(r#"{{"Id":"{id}"}}"#))
        }
        async fn configure_registries(&self, _registries_csv: &str) -> Result<()> {
            Ok(())
        }
        async fn prune_images(&self, _engines: &[String], _all: bool) -> Result<String> {
            Ok("pruned".into())
        }
        async fn tag_image(&self, _engine: &str, _image_id: &str, _target_tag: &str) -> Result<()> {
            Ok(())
        }
        async fn get_image_history(&self, _engine: &str, image_id: &str) -> Result<Vec<String>> {
            Ok(vec![format!("layer of {image_id}")])
        }
    }

    fn ctx_with(engine: Arc<FakeEngine>) -> CommandCtx {
        CommandCtx::new(engine as Arc<dyn EngineClient>, vec!["fake".into()])
    }

    #[tokio::test]
    async fn test_snapshot_collects_all_categories() {
        let ctx = ctx_with(Arc::new(FakeEngine::default()));
        let (data, errors) = snapshot(&ctx).await.expect("snapshot");
        assert!(errors.is_empty());
        assert_eq!(data.running.len(), 1);
        assert!(data.stopped.is_empty());
        assert!(data.generated_at <= Utc::now());
    }

    #[tokio::test]
    async fn test_snapshot_reports_partial_failures() {
        let fake = Arc::new(FakeEngine {
            fail_containers: true,
            fail_volumes: true,
            ..FakeEngine::default()
        });
        let ctx = ctx_with(fake);
        let (data, errors) = snapshot(&ctx)
            .await
            .expect("snapshot must not fail outright");
        // Failed categories degrade to empty lists with descriptive errors.
        assert!(data.running.is_empty());
        assert!(data.volumes.is_empty());
        // Successful categories still populate.
        assert!(data.images.is_empty());
        assert_eq!(
            errors.len(),
            2,
            "expected one error each for containers and volumes: {errors:?}"
        );
        assert!(errors.iter().any(|e| e.contains("Containers:")));
        assert!(errors.iter().any(|e| e.contains("Volumes:")));
    }

    #[tokio::test]
    async fn test_apply_action_dispatches_by_kind() {
        let fake = Arc::new(FakeEngine::default());
        let ctx = ctx_with(Arc::clone(&fake));
        let reference = ResourceRef {
            kind: ResourceKind::Container,
            engine: "fake".into(),
            id: "c1".into(),
        };
        apply_action(&ctx, &reference, ResourceAction::Stop)
            .await
            .expect("apply");
        let recorded = fake.recorded();
        assert_eq!(
            recorded,
            vec![("fake".into(), "c1".into(), ResourceAction::Stop)]
        );
    }

    #[tokio::test]
    async fn test_container_logs_passes_tail() {
        let fake = Arc::new(FakeEngine::default());
        let ctx = ctx_with(Arc::clone(&fake));
        let reference = ResourceRef {
            kind: ResourceKind::Container,
            engine: "fake".into(),
            id: "c9".into(),
        };
        let logs = container_logs(&ctx, &reference, 42).await.expect("logs");
        assert_eq!(logs, vec!["c9 log line"]);
        assert_eq!(*fake.last_tail.lock().expect("lock"), Some(42));
    }

    #[tokio::test]
    async fn test_container_logs_rejects_wrong_kind() {
        let ctx = ctx_with(Arc::new(FakeEngine::default()));
        let reference = ResourceRef {
            kind: ResourceKind::Pod,
            engine: "fake".into(),
            id: "p1".into(),
        };
        let result = container_logs(&ctx, &reference, 50).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_inspect_and_history_and_search() {
        let ctx = ctx_with(Arc::new(FakeEngine::default()));

        let output = inspect(
            &ctx,
            &ResourceRef {
                kind: ResourceKind::Container,
                engine: "fake".into(),
                id: "c7".into(),
            },
        )
        .await
        .expect("inspect");
        assert!(output.contains(r#""Id":"c7""#));

        let history = image_history(
            &ctx,
            &ResourceRef {
                kind: ResourceKind::Image,
                engine: "fake".into(),
                id: "img3".into(),
            },
        )
        .await
        .expect("history");
        assert_eq!(history, vec!["layer of img3"]);

        let results = search_images(&ctx, "rust").await.expect("search");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "rust-image");
    }
}
